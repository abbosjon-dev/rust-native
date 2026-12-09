//! CSS anchor positioning: `anchor-name`, `position-anchor`, `anchor()`, `position-area`.

use nur::backend::Backend as _;
use nur::el;
use nur_native::{Headless, Options};

#[test]
fn anchored_popovers() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(600, 400), || {
        el("div")
            .child(el("div").style("height", "100px"))
            .child(el("button").attr("id", "btn").child("Menyu"))
            .child(el("div").attr("id", "tip"))
            .child(el("div").attr("id", "above"))
            .child(el("div").attr("id", "side"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "#btn { anchor-name: --b; margin-left: 150px; width: 100px; height: 30px }
         #tip { position: absolute; position-anchor: --b; top: calc(anchor(bottom) + 4px);
                left: anchor(left); width: 80px; height: 20px }
         #above { position: absolute; position-anchor: --b; position-area: top; width: 40px; height: 10px }
         #side { position: absolute; left: anchor(--b right); top: anchor(--b center); width: 10px; height: 10px }",
    );
    h.settle();
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    let btn = r("btn");
    let tip = r("tip");
    assert_eq!(
        (tip.x, tip.y),
        (btn.x, btn.y + btn.h + 4.0),
        "{btn:?} {tip:?}"
    );
    let above = r("above");
    assert_eq!(above.y + above.h, btn.y);
    assert_eq!(above.x, btn.x + (btn.w - 40.0) / 2.0);
    let side = r("side");
    assert_eq!((side.x, side.y), (btn.x + btn.w, btn.y + btn.h / 2.0));
}

#[test]
fn flip_and_anchor_size() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 200), || {
        el("div")
            .child(el("div").style("height", "160px"))
            .child(el("button").attr("id", "btn").child("Pastda"))
            .child(el("div").attr("id", "menu"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "#btn { anchor-name: --b; width: 120px; height: 30px }
         #menu { position: absolute; position-anchor: --b; position-area: bottom span-right;
                 position-try-fallbacks: flip-block; width: anchor-size(width); height: 60px }",
    );
    h.settle();
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    let (btn, menu) = (r("btn"), r("menu"));
    // Pastda joy yo'q — menyu tugma ustiga o'tadi; eni tugmaniki.
    assert_eq!(menu.w, btn.w);
    assert_eq!(menu.y + menu.h, btn.y, "{btn:?} {menu:?}");
    assert_eq!(menu.x, btn.x);
}
