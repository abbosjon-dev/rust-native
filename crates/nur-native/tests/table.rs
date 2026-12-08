//! `<table>`: ustunlar eni kontentdan, qatorlar balandligi, colspan, border-spacing.

use nur::el;
use nur_native::{Headless, Options};

#[test]
fn columns_align_across_rows() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(500, 300), || {
        el("table")
            .attr("id", "t")
            .style("border-collapse", "collapse")
            .child(
                el("thead").child(
                    el("tr")
                        .child(el("th").attr("id", "h1").child("A"))
                        .child(el("th").attr("id", "h2").child("B")),
                ),
            )
            .child(
                el("tbody")
                    .child(
                        el("tr")
                            .child(el("td").attr("id", "a1").child("qisqa"))
                            .child(el("td").attr("id", "b1").child("x")),
                    )
                    .child(
                        el("tr")
                            .child(el("td").attr("id", "a2").child("ancha uzunroq matn"))
                            .child(
                                el("td")
                                    .attr("id", "b2")
                                    .child(el("div").style("height", "40px").child("y")),
                            ),
                    )
                    .child(
                        el("tr").child(el("td").attr("id", "wide").attr("colspan", "2").child("z")),
                    ),
            )
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    let (a1, a2, b1, b2, h2) = (r("a1"), r("a2"), r("b1"), r("b2"), r("h2"));
    assert_eq!(a1.w, a2.w, "bir ustun — bir xil en");
    assert_eq!(b1.x, b2.x, "2-ustun bir chiziqda");
    assert_eq!(h2.x, b1.x, "sarlavha ham");
    assert!(
        a2.w > 100.0 && b1.x >= a2.x + a2.w,
        "1-ustun eng uzun matnga sig'adi"
    );
    assert_eq!(a2.h, b2.h, "qatordagi kataklar bir xil balandlikda");
    assert!(b2.h >= 40.0);
    let wide = r("wide");
    assert!(
        (wide.w - (b2.x + b2.w - a2.x)).abs() < 0.5,
        "colspan=2 — ikki ustun eni"
    );
    let t = r("t");
    assert!(
        t.w < 400.0,
        "jadval eni — kontentdan (shrink-to-fit): {t:?}"
    );
}
