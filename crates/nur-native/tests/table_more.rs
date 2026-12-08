//! Jadval: `rowspan`, `<caption>`, `table-layout: fixed`, katak `vertical-align`.

use nur::backend::Backend as _;
use nur::el;
use nur_native::{Headless, Options};

fn td(id: &str, text: &str) -> nur::El {
    el("td").attr("id", id).child(text.to_owned())
}

#[test]
fn rowspan_caption_valign() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 400), || {
        el("table")
            .child(el("caption").attr("id", "cap").child("Jadval"))
            .child(
                el("tbody")
                    .child(
                        el("tr")
                            .child(td("a", "A").attr("rowspan", "2"))
                            .child(td("b", "B"))
                            .child(td("c", "C")),
                    )
                    .child(el("tr").child(td("d", "D")).child(td("e", "E")))
                    .child(
                        el("tr")
                            .child(td("f", "F"))
                            .child(td("g", "G"))
                            .child(td("h", "H")),
                    ),
            )
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "body { margin: 0 } table { border-spacing: 0 }
         td { width: 50px; height: 30px; padding: 0 }
         #a { vertical-align: bottom } #b { vertical-align: top }",
    );
    h.settle();
    let rect = |id: &str| {
        h.backend
            .rect_of(h.backend.find_by_attr("id", id).expect(id))
            .expect(id)
    };
    let (cap, a, b, d, e, f) = (
        rect("cap"),
        rect("a"),
        rect("b"),
        rect("d"),
        rect("e"),
        rect("f"),
    );
    assert_eq!(cap.y, 0.0);
    assert!(a.y >= cap.h - 0.5, "qatorlar caption ostida: {a:?} {cap:?}");
    // A ikki qator balandligida; D va E ikkinchi qatorda, A dan o'ngda.
    assert_eq!(a.h, 60.0, "rowspan: {a:?}");
    assert_eq!((d.x, d.y), (b.x, b.y + 30.0), "D — B ostida: {d:?} {b:?}");
    assert_eq!(e.x, rect("c").x);
    assert_eq!(f.x, a.x, "3-qator yana 1-ustundan");
    // Matn: A pastda, B tepada.
    let rects = h.backend.text_rects();
    let ty = |t: &str| {
        rects
            .iter()
            .find(|(s, _)| s == t)
            .map(|(_, r)| r.y)
            .unwrap()
    };
    assert!(ty("A") > a.y + 30.0, "A pastda: {}", ty("A"));
    assert!(ty("B") < b.y + 5.0, "B tepada: {}", ty("B"));
    // Caption markazda (jadval eni bo'yicha).
    let cx = rects
        .iter()
        .find(|(s, _)| s == "Jadval")
        .map(|(_, r)| r.x + r.w / 2.0)
        .unwrap();
    assert!((cx - 75.0).abs() < 2.0, "caption markazi: {cx}");
}

#[test]
fn fixed_layout() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 400), || {
        el("table")
            .child(
                el("tr")
                    .child(td("x", "qisqa"))
                    .child(td("y", ""))
                    .child(td("z", "")),
            )
            .child(
                el("tr")
                    .child(td("w", "juda-uzun-so'z-bu-yerda-turibdi"))
                    .child(td("v", ""))
                    .child(td("u", "")),
            )
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "body { margin: 0 } table { table-layout: fixed; width: 300px; border-spacing: 0 }
         td { padding: 0 } #x { width: 60px }",
    );
    h.settle();
    let rect = |id: &str| {
        h.backend
            .rect_of(h.backend.find_by_attr("id", id).expect(id))
            .expect(id)
    };
    assert_eq!(rect("x").w, 60.0, "birinchi qator eni");
    assert_eq!(rect("w").w, 60.0, "uzun kontent enni o'zgartirmaydi");
    assert_eq!(rect("y").w, 120.0);
    assert_eq!(rect("z").w, 120.0);
}
