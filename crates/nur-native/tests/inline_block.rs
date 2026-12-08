//! `inline-block` / `inline-flex`: kenglik kontentdan, qo'shnilar bir qatorda.

use nur::el;
use nur_native::{Headless, Options};

fn chip(id: &str, w: f32) -> nur::El {
    el("span")
        .attr("id", id)
        .style("display", "inline-flex")
        .style("height", "20px")
        .style("width", format!("{w}px"))
        .style("margin-right", "10px")
}

#[test]
fn shrink_to_fit_and_wrap() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 300), || {
        el("div")
            .style("padding", "0")
            .child(
                el("div")
                    .attr("id", "box")
                    .style("width", "200px")
                    .child(chip("a", 80.0))
                    .child(chip("b", 80.0))
                    .child(chip("c", 80.0)),
            )
            .child(
                el("div")
                    .style("text-align", "center")
                    .style("width", "200px")
                    .child(
                        el("span")
                            .attr("id", "fit")
                            .style("display", "inline-block")
                            .style("padding", "0 5px")
                            .child(
                                el("span")
                                    .attr("id", "inner")
                                    .style("display", "inline-block")
                                    .style("width", "50px")
                                    .style("height", "10px"),
                            ),
                    ),
            )
            .child(el("div").attr("id", "after").style("height", "5px"))
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    let (bx, a, bb, c) = (r("box"), r("a"), r("b"), r("c"));
    assert_eq!((a.y, bb.y), (bx.y, bx.y), "a va b bir qatorda");
    assert_eq!(bb.x - a.x, 90.0, "eni + margin");
    assert_eq!(
        (c.x, c.y),
        (a.x, a.y + 20.0),
        "c sig'madi — keyingi qatorga"
    );
    assert_eq!(bx.h, 40.0);
    let fit = r("fit");
    assert_eq!(fit.w, 60.0, "kontent eni + padding");
    assert_eq!(fit.x - bx.x, 70.0, "text-align: center");
    assert_eq!(r("after").y, fit.y + fit.h);
}
