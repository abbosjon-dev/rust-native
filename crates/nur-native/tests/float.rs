//! `float: left/right`, matn float atrofida oqadi, `clear`, `display: flow-root`.

use nur::backend::Backend as _;
use nur::el;
use nur_native::{Headless, Options};

const TEXT: &str = "Lorem ipsum dolor sit amet consectetur adipiscing elit sed do \
    eiusmod tempor incididunt ut labore et dolore magna aliqua ut enim ad minim \
    veniam quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo";

#[test]
fn text_wraps_around_floats() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 600), || {
        el("div")
            .attr("id", "box")
            .child(el("div").attr("id", "l"))
            .child(el("div").attr("id", "r"))
            .child(el("p").attr("id", "p").child(TEXT))
            .child(el("div").attr("id", "c"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "body { margin: 0 } #box { width: 300px; }
         #l { float: left; width: 80px; height: 60px; margin-right: 10px; background: red }
         #r { float: right; width: 50px; height: 100px; background: blue }
         p { margin: 0; font-size: 14px; line-height: 20px }
         #c { clear: both; height: 10px; background: green }",
    );
    h.settle();
    if std::env::var_os("NUR_SHOTS").is_some() {
        let _ = h.save_png("/tmp/float.png");
    }
    let rect = |id: &str| {
        let n = h.backend.find_by_attr("id", id).expect(id);
        h.backend.rect_of(n).expect(id)
    };
    let (l, r, p, c) = (rect("l"), rect("r"), rect("p"), rect("c"));
    assert_eq!((l.x, l.y, l.w, l.h), (0.0, 0.0, 80.0, 60.0), "chap float");
    assert_eq!((r.x, r.y, r.w), (250.0, 0.0, 50.0), "o'ng float");
    // Paragraf floatlarni e'tiborsiz qoldiradi (blok), lekin qatorlari qisqaradi.
    assert_eq!(p.y, 0.0);
    let text = h.backend.painted_text();
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines.len() >= 5, "{text}");
    // Ikkala float yonidagi qatorlar tor (160px), pastdagilari keng (300px).
    let max_len = |a: &[&str]| a.iter().map(|l| l.len()).max().unwrap_or(0);
    assert!(max_len(&lines[..3]) < max_len(&lines[5..]), "{lines:?}");
    // Qizil float ustida matn yo'q: chap 90px dagi piksellar faqat qizil.
    let k = h.render();
    let s = k.w / 400;
    for y in (0..60 * s).step_by(3) {
        for x in (0..80 * s).step_by(3) {
            let px = k.px[y * k.w + x];
            assert_eq!(px & 0xffffff, 0xff0000, "float ustida matn: {x},{y}");
        }
    }
    // clear: both — eng uzun float ostida.
    assert!(c.y >= 100.0, "clear: {c:?}");
}

#[test]
fn flow_root_contains_floats() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 400), || {
        el("div")
            .child(
                el("div")
                    .attr("id", "a")
                    .child(el("div").attr("class", "f")),
            )
            .child(
                el("div")
                    .attr("id", "b")
                    .child(el("div").attr("class", "f")),
            )
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "body { margin: 0 }
         .f { float: left; width: 30px; height: 70px }
         #a { display: flow-root } #b { overflow: hidden }",
    );
    h.settle();
    let rect = |id: &str| {
        let n = h.backend.find_by_attr("id", id).expect(id);
        h.backend.rect_of(n).expect(id)
    };
    assert_eq!(rect("a").h, 70.0, "flow-root");
    assert_eq!(rect("b").h, 70.0, "overflow: hidden");
    assert_eq!(rect("b").y, 70.0);
}
