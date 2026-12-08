//! `<a href>`: brauzer ko'rinishi, tashqi havola tizimda ochiladi, `#id` — aylantirish.

use nur::el;
use nur_native::{Headless, Options};

#[test]
fn external_links_and_anchors() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 200), || {
        el("div")
            .child(
                el("a")
                    .attr("href", "https://example.org/")
                    .attr("id", "ext")
                    .child("Sayt"),
            )
            .child(
                el("a")
                    .attr("href", "#pastda")
                    .attr("id", "jump")
                    .child("Pastga"),
            )
            .child(
                el("a")
                    .attr("href", "/ichki")
                    .attr("id", "rel")
                    .child("Ichki"),
            )
            .child(el("div").style("height", "800px"))
            .child(el("h2").attr("id", "pastda").child("Pastki bo'lim"))
            .child(el("div").style("height", "800px"))
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    let ext = b.find_by_attr("id", "ext").unwrap();
    assert!(h.click(ext));
    assert_eq!(b.take_open_urls(), vec!["https://example.org/".to_owned()]);
    assert!(h.click(b.find_by_attr("id", "rel").unwrap()));
    assert!(
        b.take_open_urls().is_empty(),
        "nisbiy havola tashqarida ochilmaydi"
    );

    let target = b.find_by_attr("id", "pastda").unwrap();
    let before = b.rect_of(target).unwrap().y;
    assert!(before > 500.0);
    assert!(h.click(b.find_by_attr("id", "jump").unwrap()));
    h.settle();
    let after = b.rect_of(target).unwrap().y;
    assert!(
        after.abs() < 2.0,
        "#pastda — oyna tepasida: {before} → {after}"
    );
}

#[test]
fn link_default_look() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(200, 60), || {
        el("div")
            .style("background", "white")
            .style("font-size", "20px")
            .child(el("a").attr("href", "https://x.uz").child("havola"))
    }) else {
        return;
    };
    h.settle();
    let c = h.render();
    let blue =
        c.px.iter()
            .filter(|&&p| (p >> 16) & 255 < 60 && (p >> 8) & 255 < 60 && p & 255 > 200)
            .count();
    assert!(blue > 60, "ko'k rang va tag chiziq: {blue}");
    h.backend.pointer_move(20.0, 12.0);
    assert!(matches!(
        h.backend.cursor(),
        nur_native::style::Cursor::Pointer
    ));
}

#[test]
fn target_and_scroll_margin() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 200), || {
        el("div")
            .child(el("a").attr("href", "#b").attr("id", "jump").child("B ga"))
            .child(el("div").style("height", "800px"))
            .child(el("h2").attr("id", "b").child("B bo'lim"))
            .child(el("div").style("height", "800px"))
    }) else {
        return;
    };
    use nur::backend::Backend as _;
    h.backend.add_stylesheet(
        "html { scroll-padding-top: 30px } h2 { scroll-margin-top: 10px; height: 20px; margin: 0 }
         h2:target { height: 44px }",
    );
    h.settle();
    let b = &h.backend;
    let target = b.find_by_attr("id", "b").unwrap();
    assert_eq!(b.rect_of(target).unwrap().h, 20.0, ":target hali yo'q");
    assert!(h.click(b.find_by_attr("id", "jump").unwrap()));
    h.settle();
    let r = b.rect_of(target).unwrap();
    assert_eq!(r.h, 44.0, ":target");
    assert!((r.y - 40.0).abs() < 2.0, "padding 30 + margin 10: {r:?}");
}
