//! `@font-face`: fayldan shrift oilasi.

use nur::backend::Backend as _;
use nur::el;
use nur_native::{Headless, Options};

const MONO: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf";

#[test]
fn font_face_family() {
    if std::fs::metadata(MONO).is_err() {
        return;
    }
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 200), || {
        el("div")
            .child(el("p").attr("class", "m").child("iiii"))
            .child(el("p").attr("class", "m").child("MMMM"))
            .child(el("p").child("iiii"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(&format!(
        "@font-face {{ font-family: 'Maxsus Mono'; src: local(x), url(\"{MONO}\") format('truetype'); }}
         .m {{ font-family: \"Maxsus Mono\", sans-serif; font-size: 20px }}
         p {{ font-size: 20px }}"
    ));
    h.settle();
    let rects = h.backend.text_rects();
    let widths: Vec<f32> = rects.iter().map(|r| r.1.w).collect();
    assert_eq!(widths.len(), 3, "{rects:?}");
    // Monospace: "iiii" va "MMMM" teng; oddiy shriftda "iiii" ancha tor.
    assert!((widths[0] - widths[1]).abs() < 0.5, "{widths:?}");
    assert!(widths[2] < widths[0] * 0.7, "{widths:?}");
}

#[test]
fn registered_property() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 200), || {
        el("div")
            .attr("id", "outer")
            .child(el("div").attr("id", "inner"))
            .child(el("div").attr("id", "plain"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "@property --w { syntax: '<length>'; inherits: false; initial-value: 30px }
         @property --h { syntax: '<length>'; inherits: true; initial-value: 7px }
         #outer { --w: 100px; --h: 12px; width: var(--w); height: 50px }
         #inner { width: var(--w); height: var(--h) }
         #plain { width: var(--w); height: var(--h) }",
    );
    h.settle();
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    assert_eq!(r("outer").w, 100.0);
    // inherits: false — bola boshlang'ich qiymatni oladi; inherits: true — otadan.
    assert_eq!((r("inner").w, r("inner").h), (30.0, 12.0));
}
