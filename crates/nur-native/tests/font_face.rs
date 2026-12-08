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
