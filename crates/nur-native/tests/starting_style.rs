//! `@starting-style`: element paydo bo'lganda o'tish boshlang'ich uslubdan boshlanadi.

use nur::backend::Backend as _;
use nur::el;
use nur_native::{Headless, Options};

#[test]
fn entry_transition() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 200), || {
        el("div")
            .child(el("div").attr("id", "x"))
            .child(el("div").attr("id", "y"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "#x, #y { height: 10px; width: 200px; transition: width 1s linear }
         @starting-style { #x { width: 0px } }",
    );
    let b = &h.backend;
    let w = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap().w;
    h.render();
    assert!(w("x") < 20.0, "boshida {}", w("x"));
    assert_eq!(w("y"), 200.0, "@starting-style yo'q — darhol");
    h.advance(500);
    h.render();
    assert!((w("x") - 100.0).abs() < 20.0, "o'rtada {}", w("x"));
    h.settle();
    assert_eq!(w("x"), 200.0);
}
