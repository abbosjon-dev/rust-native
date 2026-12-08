//! `@container` so'rovlari: `container-type`, `container-name`, nomli/nomsiz shartlar.

use nur::backend::Backend as _;
use nur::el;
use nur_native::{Headless, Options};

#[test]
fn container_queries() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(800, 400), || {
        el("div")
            .child(
                el("div")
                    .attr("class", "card")
                    .attr("id", "narrow")
                    .style("width", "300px")
                    .child(el("div").attr("class", "t").attr("id", "tn")),
            )
            .child(
                el("div")
                    .attr("class", "card")
                    .attr("id", "wide")
                    .style("width", "500px")
                    .child(
                        el("div")
                            .attr("class", "t")
                            .attr("id", "tw")
                            .child(el("span").attr("class", "inner").attr("id", "iw")),
                    ),
            )
            .child(el("div").attr("class", "t").attr("id", "loose"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        ".card { container: card / inline-size; padding: 10px }
         .t { width: 10px; height: 10px }
         @container card (min-width: 400px) { .t { width: 77px } }
         @container (width < 400px) { .t { height: 33px } }
         .inner { display: block; container-type: inline-size; }
         .t { .x { color: red } @container card (min-width: 1000px) { & { width: 1px } } }",
    );
    h.settle();
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    assert_eq!(
        (r("tn").w, r("tn").h),
        (10.0, 33.0),
        "tor karta (280px kontent)"
    );
    assert_eq!((r("tw").w, r("tw").h), (77.0, 10.0), "keng karta (480px)");
    // Konteynersiz element — so'rovlar mos kelmaydi.
    assert_eq!((r("loose").w, r("loose").h), (10.0, 10.0));
}

#[test]
fn container_units() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(800, 400), || {
        el("div").child(
            el("div")
                .attr("class", "box")
                .style("width", "400px")
                .style("height", "200px")
                .child(el("div").attr("id", "a"))
                .child(el("div").attr("id", "b")),
        )
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        ".box { container-type: size }
         #a { width: 50cqw; height: 10cqh }
         #b { width: calc(25cqi + 10px); height: 5vmin }",
    );
    h.settle();
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    assert_eq!((r("a").w, r("a").h), (200.0, 20.0));
    assert_eq!((r("b").w, r("b").h), (110.0, 20.0));
}
