//! Ustki aylantirish chiziqlari: chizilishi, tutqichni sudrash, trekni bosish.

use nur::{el, text};
use nur_native::{Headless, Options};

fn scroller() -> Option<Headless> {
    let h = Headless::new(&Options::new("t").ephemeral().size(300, 300), || {
        el("div")
            .attr("id", "s")
            .style("position", "absolute")
            .style("left", "50px")
            .style("top", "50px")
            .style("width", "200px")
            .style("height", "200px")
            .style("overflow-y", "auto")
            .style("background", "rgb(255, 255, 255)")
            .child(el("div").style("height", "1000px").child(text("Uzun")))
    })?;
    h.settle();
    h.render();
    Some(h)
}

fn darkness(h: &Headless, x: usize, y: usize) -> u32 {
    let c = h.render();
    255 - (c.px[y * c.w + x] & 255)
}

#[test]
fn thumb_drawn_and_draggable() {
    let Some(h) = scroller() else { return };
    let b = &h.backend;
    let inner = b.find_text("Uzun").expect("matn");
    let y0 = b.rect_of(inner).unwrap().y;
    let off_of = |h: &Headless| {
        h.render();
        y0 - h.backend.rect_of(inner).unwrap().y
    };
    // Tutqich: o'ng chetda, yuqorida (200·200/1000 = 40 px baland).
    assert!(darkness(&h, 245, 70) > 40, "tutqich ko'rinadi");
    assert!(darkness(&h, 245, 200) < 10, "trekning pastida tutqich yo'q");
    assert!(darkness(&h, 150, 70) < 10);

    // Sudrash: 40 px pastga → (1000-200)/(194-40) ≈ 5.2 marta ko'p.
    b.pointer_move(245.0, 70.0);
    b.pointer_down(245.0, 70.0);
    b.pointer_move(245.0, 110.0);
    b.pointer_up(245.0, 110.0);
    let off = off_of(&h);
    assert!((off - 40.0 * 800.0 / 154.0).abs() < 2.0, "siljish {off}");
    h.render();
    assert!(darkness(&h, 245, 110) > 40, "tutqich ergashdi");

    // Trekni pastroq bosish — bir sahifa (0.9 × 200).
    b.pointer_down(245.0, 240.0);
    b.pointer_up(245.0, 240.0);
    assert!((off_of(&h) - off - 180.0).abs() < 1.0);
    // Tepasini bosish — orqaga.
    h.render();
    b.pointer_down(245.0, 56.0);
    b.pointer_up(245.0, 56.0);
    assert!((off_of(&h) - off).abs() < 1.0);
}

#[test]
fn page_scrollbar_when_document_overflows() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 300), || {
        el("div").style("height", "900px").child(text("Sahifa"))
    }) else {
        return;
    };
    h.settle();
    assert!(darkness(&h, 296, 20) > 40, "hujjat chizig'i");
    h.backend.pointer_move(296.0, 20.0);
    assert_eq!(h.backend.cursor(), nur_native::style::Cursor::Default);
}
