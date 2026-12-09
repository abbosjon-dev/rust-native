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

#[test]
fn content_visibility_hidden_skips_contents() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 200), || {
        el("div")
            .child(
                el("section")
                    .attr("id", "s")
                    .child(el("p").child("Yashirin matn")),
            )
            .child(el("p").attr("id", "after").child("Keyin"))
    }) else {
        return;
    };
    h.backend
        .add_stylesheet("p { margin: 0 } #s { content-visibility: hidden; padding: 5px }");
    h.settle();
    let t = h.backend.painted_text();
    assert!(!t.contains("Yashirin"), "{t}");
    assert!(t.contains("Keyin"));
    let s = h
        .backend
        .rect_of(h.backend.find_by_attr("id", "s").unwrap())
        .unwrap();
    assert!(s.h <= 10.5, "faqat padding qoladi: {s:?}");
    h.backend
        .add_stylesheet("#s { contain-intrinsic-size: auto 120px }");
    h.settle();
    let s = h
        .backend
        .rect_of(h.backend.find_by_attr("id", "s").unwrap())
        .unwrap();
    assert!((s.h - 120.0).abs() < 0.5, "o'rinbosar bo'y: {s:?}");
}

#[test]
fn white_space_collapse_preserve() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 200), || {
        el("p").attr("id", "p").child("a\nb")
    }) else {
        return;
    };
    h.settle();
    let one = h
        .backend
        .rect_of(h.backend.find_by_attr("id", "p").unwrap())
        .unwrap()
        .h;
    h.backend
        .add_stylesheet("#p { white-space-collapse: preserve-breaks }");
    h.settle();
    let two = h
        .backend
        .rect_of(h.backend.find_by_attr("id", "p").unwrap())
        .unwrap()
        .h;
    assert!(two > one * 1.5, "{one} {two}");
}

#[test]
fn counter_style_and_string_markers() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 300), || {
        el("div")
            .child(
                el("ol")
                    .attr("class", "c")
                    .child(el("li").child("bir"))
                    .child(el("li").child("ikki"))
                    .child(el("li").child("uch")),
            )
            .child(el("ul").attr("class", "s").child(el("li").child("strelka")))
            .child(
                el("ol")
                    .attr("class", "f")
                    .child(el("li").child("a"))
                    .child(el("li").child("b")),
            )
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "@counter-style yulduz { system: cyclic; symbols: '★' '☆'; suffix: ' ' } \
         @counter-style harf { system: alphabetic; symbols: A B; prefix: '('; suffix: ') ' } \
         li { list-style-position: inside } .c { list-style-type: yulduz } .s { list-style: '→ ' } .f { list-style-type: harf }",
    );
    h.settle();
    let t = h.backend.painted_text();
    assert!(t.contains("★") && t.contains("☆"), "{t}");
    assert!(t.contains("→"), "{t}");
    assert!(t.contains("(A)") && t.contains("(B)"), "{t}");
}

#[test]
fn popover_toggles_and_light_dismisses() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 300), || {
        el("div")
            .child(
                el("button")
                    .attr("id", "b")
                    .attr("popovertarget", "p")
                    .child("Ochish"),
            )
            .child(
                el("div")
                    .attr("id", "p")
                    .attr("popover", "")
                    .child("Menyu matni"),
            )
    }) else {
        return;
    };
    h.backend
        .add_stylesheet(":popover-open { outline: 2px solid red }");
    h.settle();
    let b = &h.backend;
    assert!(!b.painted_text().contains("Menyu"));
    h.click(b.find_by_attr("id", "b").unwrap());
    h.settle();
    assert!(b.painted_text().contains("Menyu"), "{}", b.painted_text());
    // O'rtada joylashgan.
    let p = b.find_by_attr("id", "p").unwrap();
    let r = b.rect_of(p).unwrap();
    assert!((r.x + r.w / 2.0 - 200.0).abs() < 2.0, "{r:?}");
    // Ichiga bosish yopmaydi, tashqariga — yopadi.
    h.click(p);
    h.settle();
    assert!(b.painted_text().contains("Menyu"));
    h.click_at(390.0, 290.0);
    h.settle();
    assert!(!b.painted_text().contains("Menyu"));
    // Escape ham yopadi.
    h.click(b.find_by_attr("id", "b").unwrap());
    h.settle();
    assert!(b.painted_text().contains("Menyu"));
    b.key("Escape", None, false, false);
    h.settle();
    assert!(!b.painted_text().contains("Menyu"));
}

#[test]
fn popover_backdrop_covers_viewport() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(200, 100), || {
        el("div")
            .child(
                el("button")
                    .attr("id", "b")
                    .attr("popovertarget", "p")
                    .child("Ochish"),
            )
            .child(el("div").attr("id", "p").attr("popover", "").child("Menyu"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "body { background: white } [popover]::backdrop { background: rgb(0,0,255) }",
    );
    h.settle();
    let corner = |c: &nur_native::raster::Canvas| c.px[(c.h - 2) * c.w + 2] & 0xffffff;
    assert_ne!(corner(&h.render()), 0x0000ff);
    h.click(h.backend.find_by_attr("id", "b").unwrap());
    h.settle();
    assert_eq!(corner(&h.render()), 0x0000ff);
}
