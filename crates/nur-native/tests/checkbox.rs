//! Brauzer ko'rinishidagi checkbox/radio va `accent-color`.

use nur::el;
use nur_native::{Headless, Options};

fn has_color(h: &Headless, want: impl Fn(u32, u32, u32) -> bool) -> usize {
    let c = h.render();
    c.px.iter()
        .filter(|&&p| want((p >> 16) & 255, (p >> 8) & 255, p & 255))
        .count()
}

#[test]
fn default_checkbox_toggles_and_uses_accent() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(120, 60), || {
        el("div")
            .style("background", "white")
            .style("accent-color", "#e00000")
            .child(el("input").attr("type", "checkbox").attr("id", "c"))
            .child(el("input").attr("type", "radio").attr("id", "r"))
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    let c = b.find_by_attr("id", "c").unwrap();
    let r = b.rect_of(c).unwrap();
    assert_eq!((r.w, r.h), (13.0, 13.0), "brauzerdagi o'lcham");
    let red = |h: &Headless| has_color(h, |r, g, b| r > 200 && g < 60 && b < 60);
    let grey = has_color(&h, |r, g, b| (100..140).contains(&r) && r == g && g == b);
    assert!(grey > 20, "belgilanmagan — kulrang ramka: {grey}");
    assert_eq!(red(&h), 0);
    assert!(h.click(c));
    h.settle();
    assert!(red(&h) > 60, "belgilangan — accent-color foni");
    let before = red(&h);
    assert!(h.click(b.find_by_attr("id", "r").unwrap()));
    h.settle();
    assert!(red(&h) > before + 30, "radio ham belgilandi");
}
