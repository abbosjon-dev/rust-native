//! Brauzer standart uslublari: `<dialog open>`, `<q>`, `abbr[title]`, `dl/dd`, `fieldset`.

use nur::backend::Backend as _;
use nur::el;
use nur_native::{Headless, Options};

#[test]
fn ua_styles() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 400), || {
        el("div")
            .child(el("dialog").attr("id", "closed").child("yopiq"))
            .child(
                el("dialog")
                    .attr("id", "open")
                    .attr("open", "")
                    .child("Salom"),
            )
            .child(el("p").child(el("q").child("iqtibos")))
            .child(
                el("dl")
                    .child(el("dt").child("atama"))
                    .child(el("dd").attr("id", "dd").child("izoh")),
            )
            .child(
                el("fieldset")
                    .attr("id", "fs")
                    .child(el("legend").child("Guruh")),
            )
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    let rect = |id: &str| b.find_by_attr("id", id).and_then(|n| b.rect_of(n));
    assert!(rect("closed").is_none(), "yopiq dialog ko'rinmaydi");
    assert!(!b.painted_text().contains("yopiq"));
    let d = rect("open").expect("ochiq dialog");
    assert!(d.w < 200.0, "kontent eni: {d:?}");
    assert!(((d.x + d.w / 2.0) - 200.0).abs() < 2.0, "markazda: {d:?}");
    let t = b.painted_text();
    assert!(t.contains("“iqtibos”"), "{t}");
    assert_eq!(rect("dd").unwrap().x, 40.0, "dd chekinishi");
    assert!(rect("fs").unwrap().h > 20.0);
}

#[test]
fn width_keywords() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 400), || {
        el("div")
            .child(
                el("div")
                    .attr("id", "fit")
                    .style("width", "fit-content")
                    .child("qisqa matn"),
            )
            .child(
                el("div")
                    .attr("id", "min")
                    .style("width", "min-content")
                    .child("bir ikki uch"),
            )
            .child(el("div").attr("id", "auto").child("qisqa matn"))
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    let w = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap().w;
    assert!(w("fit") < 120.0, "fit-content: {}", w("fit"));
    assert!(w("min") < w("fit"), "min-content — eng uzun so'z");
    assert_eq!(w("auto"), 400.0);
}

#[test]
fn quotes_property_and_nesting() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(500, 200), || {
        el("div")
            .child(el("p").child(el("q").child("Tashqi ").child(el("q").child("ichki"))))
            .child(
                el("p")
                    .attr("lang", "uz")
                    .attr("class", "uz")
                    .child(el("q").child("Salom")),
            )
    }) else {
        return;
    };
    h.backend.add_stylesheet(".uz { quotes: '«' '»' '„' '“' }");
    h.settle();
    let t = h.backend.painted_text();
    assert!(t.contains("“Tashqi ‘ichki’”"), "{t}");
    assert!(t.contains("«Salom»"), "{t}");
}

#[test]
fn list_style_image_paints_marker_image() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 120), || {
        el("ul").child(el("li").attr("id", "a").child("Bandi"))
    }) else {
        return;
    };
    h.backend
        .add_stylesheet("ul { padding-left: 40px; margin: 0 } li { list-style-image: radial-gradient(circle, rgb(255,0,0) 4px, transparent) }");
    h.settle();
    let c = h.render();
    let red =
        c.px.iter()
            .enumerate()
            .filter(|(i, p)| {
                let (r, g, b) = ((**p >> 16) & 255, (**p >> 8) & 255, **p & 255);
                (i % c.w) < 40 && r > 200 && g < 60 && b < 60
            })
            .count();
    assert!(red > 10, "marker rasm chizilmadi: {red}");
    assert!(!h.backend.painted_text().contains('•'));
}
