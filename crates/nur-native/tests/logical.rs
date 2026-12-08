//! Mantiqiy xossalar: `margin-inline-start`, `padding-block`, `inset-inline-end`,
//! `block-size`, `max-inline-size`, `border-inline-start` (ltr va rtl).

use nur::backend::Backend as _;
use nur::el;
use nur_native::{Headless, Options};

#[test]
fn logical_to_physical() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 300), || {
        el("div")
            .style("position", "relative")
            .style("width", "300px")
            .style("height", "200px")
            .child(el("div").attr("id", "a"))
            .child(
                el("div")
                    .attr("dir", "rtl")
                    .child(el("div").attr("id", "b")),
            )
            .child(el("div").attr("id", "c"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "body { margin: 0 }
         #a { margin-inline-start: 20px; block-size: 30px; max-inline-size: 100px;
              border-inline-start: 4px solid red; padding-block: 5px 7px; }
         #b { margin-inline-start: 20px; inline-size: 50px; block-size: 10px; }
         #c { position: absolute; inset-block-start: 15px; inset-inline-end: 10px;
              inline-size: 40px; block-size: 40px; }",
    );
    h.settle();
    let rect = |id: &str| {
        let n = h.backend.find_by_attr("id", id).expect(id);
        h.backend.rect_of(n).expect("ko'rinadi")
    };
    let a = rect("a");
    assert_eq!(
        (a.x, a.w, a.h),
        (20.0, 100.0, 30.0),
        "a (border-box): {a:?}"
    );
    let b = rect("b");
    // rtl: margin-inline-start — o'ngda.
    assert_eq!((b.x, b.w), (300.0 - 20.0 - 50.0, 50.0), "b: {b:?}");
    let c = rect("c");
    assert_eq!((c.x, c.y), (300.0 - 10.0 - 40.0, 15.0), "c: {c:?}");
    // Chap chegara qizil.
    let k = h.render();
    let s = k.w as f32 / 400.0;
    let p = k.px[((a.y + 10.0) * s) as usize * k.w + ((a.x + 1.0) * s) as usize];
    assert_eq!((p >> 16) & 255, 255, "chap chegara qizil");
}
