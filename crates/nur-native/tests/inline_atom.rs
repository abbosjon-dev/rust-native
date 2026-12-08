//! Matn ichidagi atomlar: inline-block, input, tugma — qator ichida, tayanch chizig'i bo'yicha.

use nur::el;
use nur_native::{Headless, Options};

#[test]
fn atoms_sit_on_the_text_baseline() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 200), || {
        el("div")
            .style("font-size", "18px")
            .style("width", "360px")
            .child(
                el("p")
                    .attr("id", "p")
                    .style("margin", "0")
                    .child("Holat ")
                    .child(
                        el("span")
                            .attr("id", "badge")
                            .style("display", "inline-block")
                            .style("padding", "4px 8px")
                            .style("font-size", "12px")
                            .child("yangi"),
                    )
                    .child(" tugadi"),
            )
            .child(
                el("p")
                    .style("margin", "0")
                    .child("Ism: ")
                    .child(el("input").attr("id", "in"))
                    .child(el("button").attr("id", "btn").child("OK")),
            )
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    let (p, badge) = (r("p"), r("badge"));
    assert!(
        badge.x > p.x + 20.0,
        "matndan keyin, o'sha qatorda: {badge:?}"
    );
    assert!(
        badge.y >= p.y && badge.y + badge.h <= p.y + p.h + 0.5,
        "qator ichida: {badge:?} {p:?}"
    );
    // Kichik matnning pasti (≈ tayanch + descent) katta matnnikidan yuqoriroq emas.
    let text_bottom = p.y + p.h;
    assert!(
        badge.y + badge.h > text_bottom - 12.0,
        "tayanch bo'yicha, tepaga suzib ketmagan"
    );

    let (inp, btn) = (r("in"), r("btn"));
    assert!(
        (inp.y - btn.y).abs() < 4.0,
        "input va tugma bir qatorda: {inp:?} {btn:?}"
    );
    assert!(btn.x >= inp.x + inp.w - 0.5, "tugma inputdan keyin");
    assert!(
        inp.w < 300.0,
        "input — tabiiy eni, butun qator emas: {inp:?}"
    );
}
