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

#[test]
fn animation_iterations_direction_fill() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 200), || {
        el("div")
            .child(el("div").attr("id", "alt"))
            .child(el("div").attr("id", "fwd"))
            .child(el("div").attr("id", "none"))
            .child(el("div").attr("id", "rev"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "@keyframes grow { from { width: 0px } to { width: 100px } }
         div div { height: 5px; width: 10px }
         #alt { animation: grow 1s linear infinite alternate }
         #fwd { animation: grow 1s linear forwards }
         #none { animation: grow 1s linear }
         #rev { animation-name: grow; animation-duration: 1s; animation-timing-function: linear;
                animation-direction: reverse; animation-iteration-count: 2 }",
    );
    let b = &h.backend;
    let w = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap().w;
    let near = |a: f32, b: f32| (a - b).abs() < 3.0;
    h.render();
    h.advance(250);
    h.render();
    assert!(
        near(w("alt"), 25.0) && near(w("rev"), 75.0),
        "{} {}",
        w("alt"),
        w("rev")
    );
    h.advance(1000);
    h.render();
    // 1.25 s: alternate — orqaga (75), reverse 2-takror — yana 75.
    assert!(
        near(w("alt"), 75.0) && near(w("rev"), 75.0),
        "{} {}",
        w("alt"),
        w("rev")
    );
    h.advance(1000);
    h.render();
    // 2.25 s: tugaganlar — forwards oxirida, qolganlari asl enida.
    assert_eq!((w("fwd"), w("none"), w("rev")), (100.0, 10.0, 10.0));
    assert!(near(w("alt"), 25.0), "{}", w("alt"));
}
