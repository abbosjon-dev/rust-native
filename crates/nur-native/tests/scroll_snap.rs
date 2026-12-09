//! `scroll-snap-type` / `scroll-snap-align`: g'ildirak va gorizontal aylantirish nuqtalarga tortiladi.

use nur::el;
use nur_native::{Headless, Options};

fn pages(dir: &str) -> nur::El {
    let horizontal = dir == "x";
    let mut list = el("div")
        .attr("id", "list")
        .style("width", "200px")
        .style("height", "100px")
        .style("scroll-snap-type", format!("{dir} mandatory"));
    list = if horizontal {
        list.style("display", "flex").style("overflow-x", "auto")
    } else {
        list.style("overflow-y", "auto")
    };
    for i in 0..5 {
        list = list.child(
            el("div")
                .attr("id", format!("p{i}"))
                .style("flex-shrink", "0")
                .style("width", "200px")
                .style("height", "100px")
                .style("scroll-snap-align", "start")
                .child(format!("Sahifa {i}")),
        );
    }
    list
}

#[test]
fn vertical_snap() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 200), || pages("y"))
    else {
        return;
    };
    h.backend.set_smooth_scroll(false);
    h.settle();
    let b = &h.backend;
    let y = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap().y;
    let top = y("list");
    b.wheel(50.0, top + 50.0, 30.0);
    h.settle();
    assert!(
        (y("p1") - top).abs() < 0.5,
        "kichik g'ildirak — keyingi sahifa: {}",
        y("p1") - top
    );
    b.wheel(50.0, top + 50.0, 30.0);
    h.settle();
    assert!((y("p2") - top).abs() < 0.5);
    b.wheel(50.0, top + 50.0, -10.0);
    h.settle();
    assert!((y("p1") - top).abs() < 0.5, "orqaga — oldingi sahifa");
}

#[test]
fn horizontal_snap() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 200), || pages("x"))
    else {
        return;
    };
    h.backend.set_smooth_scroll(false);
    h.settle();
    let b = &h.backend;
    let list = b.find_by_attr("id", "list").unwrap();
    let r = b.rect_of(list).unwrap();
    b.wheel_x(r.x + 50.0, r.y + 50.0, 15.0);
    h.settle();
    assert_eq!(b.scroll_x_of(list), 200.0);
    b.wheel_x(r.x + 50.0, r.y + 50.0, 15.0);
    h.settle();
    assert_eq!(b.scroll_x_of(list), 400.0);
}

fn nested(contain: bool) -> Option<nur_native::Headless> {
    let h = Headless::new(&Options::new("t").ephemeral().size(300, 200), move || {
        let inner = el("div")
            .attr("id", "inner")
            .style("height", "60px")
            .style("overflow", "auto")
            .child(el("div").style("height", "120px"));
        let inner = if contain {
            inner.style("overscroll-behavior", "contain")
        } else {
            inner
        };
        el("div")
            .attr("id", "outer")
            .style("height", "150px")
            .style("overflow", "auto")
            .child(inner)
            .child(el("div").style("height", "400px"))
    })?;
    h.backend.set_smooth_scroll(false);
    h.settle();
    Some(h)
}

#[test]
fn scroll_chains_to_parent_unless_contained() {
    for contain in [false, true] {
        let Some(h) = nested(contain) else {
            return;
        };
        let b = &h.backend;
        let (inner, outer) = (
            b.find_by_attr("id", "inner").unwrap(),
            b.find_by_attr("id", "outer").unwrap(),
        );
        let r = b.rect_of(inner).unwrap();
        b.wheel(r.x + 10.0, r.y + 10.0, 100.0);
        h.settle();
        assert!(
            (b.scroll_of(inner) - 60.0).abs() < 0.5,
            "{}",
            b.scroll_of(inner)
        );
        assert!(b.scroll_of(outer) < 0.5);
        let r = b.rect_of(inner).unwrap();
        b.wheel(r.x + 10.0, r.y + 10.0, 50.0);
        h.settle();
        let o = b.scroll_of(outer);
        if contain {
            assert!(o < 0.5, "contain — ota aylanmaydi: {o}");
        } else {
            assert!(o > 40.0, "zanjir — ota aylanadi: {o}");
        }
    }
}
