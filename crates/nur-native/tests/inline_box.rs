//! Inline elementlar: fon (`<mark>`, `code`), gorizontal padding, so'z ichida uzilmaslik.

use nur::el;
use nur_native::{Headless, Options};

#[test]
fn inline_background_padding_and_glued_breaks() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 200), || {
        el("div")
            .style("background", "white")
            .style("font-size", "20px")
            .style("line-height", "30px")
            .style("width", "200px")
            .child(
                el("p")
                    .style("margin", "0")
                    .child("aaa ")
                    .child(el("mark").child("bbb")),
            )
            .child(
                el("p")
                    .style("margin", "0")
                    .child("xxxxxxxxxxxxxxx yyy")
                    .child(el("b").child("zzz")),
            )
    }) else {
        return;
    };
    h.settle();
    let c = h.render();
    let yellow = (0..30)
        .flat_map(|y| (0..200).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let p = c.px[y * c.w + x];
            (p >> 16) & 255 > 230 && (p >> 8) & 255 > 230 && p & 255 < 40
        })
        .count();
    assert!(yellow > 200, "mark — sariq fon: {yellow}");
    // "yyy" + "zzz" — bitta so'z: birga keyingi qatorga ko'chadi.
    let text = h.backend.painted_text();
    assert!(text.contains("\nyyyzzz"), "{text:?}");
}
