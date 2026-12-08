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
