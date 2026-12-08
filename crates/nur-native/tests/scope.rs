//! `@scope (ildiz) to (chegara)` va `:scope`.

use nur::backend::Backend as _;
use nur::el;
use nur_native::{Headless, Options};

#[test]
fn scoped_rules() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 400), || {
        el("div")
            .child(
                el("div")
                    .attr("class", "card")
                    .attr("id", "card")
                    .child(el("p").attr("id", "in"))
                    .child(
                        el("div")
                            .attr("class", "content")
                            .child(el("p").attr("id", "below")),
                    ),
            )
            .child(el("p").attr("id", "out"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "p { height: 10px; margin: 0 }
         @scope (.card) to (.content) {
           p { height: 33px }
           :scope { width: 222px }
         }",
    );
    h.settle();
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    assert_eq!(r("in").h, 33.0, "ildiz ichida");
    assert_eq!(r("below").h, 10.0, "chegaradan pastda — tashqarida");
    assert_eq!(r("out").h, 10.0, "ildizdan tashqarida");
    assert_eq!(r("card").w, 222.0, ":scope — ildizning o'zi");
}
