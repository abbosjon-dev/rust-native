//! `overflow-x: auto`: Shift+g'ildirak / gorizontal g'ildirak bilan aylantirish.

use nur::el;
use nur_native::{Headless, Options};

fn start() -> Option<Headless> {
    start_with(false)
}

fn start_with(no_bar: bool) -> Option<Headless> {
    let h = Headless::new(&Options::new("t").ephemeral().size(300, 200), move || {
        let mut row = el("div")
            .style("scrollbar-width", if no_bar { "none" } else { "auto" })
            .attr("id", "row")
            .style("display", "flex")
            .style("overflow-x", "auto")
            .style("width", "200px")
            .style("gap", "10px");
        for i in 0..5 {
            row = row.child(
                el("button")
                    .style("flex-shrink", "0")
                    .style("width", "100px")
                    .style("height", "40px")
                    .child(format!("B{i}")),
            );
        }
        el("div").child(row)
    })?;
    h.settle();
    Some(h)
}

#[test]
fn wheel_scrolls_row_horizontally() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    let row = b.find_by_attr("id", "row").expect("qator");
    let first = b.find_by_tag("button").expect("tugma");
    let x0 = b.rect_of(first).expect("ko'rinadi").x;
    // 5×100 + 4×10 = 540, ko'rinish 200 → eng ko'pi 340.
    b.wheel_x(50.0, 20.0, 120.0);
    h.render();
    assert_eq!(b.scroll_x_of(row), 120.0);
    let x1 = b.rect_of(first).expect("bor").x;
    assert!((x0 - x1 - 120.0).abs() < 0.5, "{x0} → {x1}");
    b.wheel_x(50.0, 20.0, 1000.0);
    h.render();
    assert_eq!(b.scroll_x_of(row), 340.0, "chegaragacha");
    // Oxirgi tugma ko'rinadi va bosiladi.
    assert!(h.click_text("B4"));
    b.wheel_x(50.0, 20.0, -1000.0);
    h.render();
    assert_eq!(b.scroll_x_of(row), 0.0);
    // Vertikal g'ildirak gorizontal qatorni surmaydi.
    b.wheel(50.0, 20.0, 60.0);
    h.render();
    assert_eq!(b.scroll_x_of(row), 0.0);
}

#[test]
fn tab_focus_reveals_hidden_button() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    let row = b.find_by_attr("id", "row").expect("qator");
    for _ in 0..5 {
        b.key("Tab", None, false, false);
        h.render();
    }
    let last = b.focused().expect("fokus");
    let r = b.rect_of(last).expect("bor");
    let v = b.rect_of(row).expect("qator");
    assert!(b.scroll_x_of(row) > 0.0);
    assert!(
        r.x >= v.x - 0.5 && r.x + r.w <= v.x + v.w + 0.5,
        "{r:?} ⊄ {v:?}"
    );
    // Orqaga birinchisiga — boshiga qaytadi.
    for _ in 0..4 {
        b.key("Tab", None, true, false);
        h.render();
    }
    assert_eq!(b.scroll_x_of(row), 0.0);
}

#[test]
fn horizontal_scrollbar_drag_and_hidden() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    let row = b.find_by_attr("id", "row").expect("qator");
    let v = b.rect_of(row).expect("qator");
    let (x, y) = (v.x + 10.0, v.y + v.h - 4.0);
    b.pointer_down(x, y);
    b.pointer_move(x + 50.0, y);
    b.pointer_up(x + 50.0, y);
    h.render();
    // Trek 200-14=186, tutqich 186·200/540 ≈ 69 → nisbat 340/117 ≈ 2.9.
    let off = b.scroll_x_of(row);
    assert!(
        (off - 50.0 * 340.0 / (186.0 - 186.0 * 200.0 / 540.0)).abs() < 2.0,
        "{off}"
    );
    assert_eq!(b.focused(), None, "chiziq bosilishi tugmaga o'tmaydi");
    if let Ok(dir) = std::env::var("NUR_SHOTS") {
        b.pointer_move(x + 50.0, y);
        h.render();
        h.save_png(&format!("{dir}/scroll-x.png")).unwrap();
    }

    // scrollbar-width: none — chiziq yo'q, bosish tugmaga tushadi.
    let Some(h) = start_with(true) else { return };
    let b = &h.backend;
    let row = b.find_by_attr("id", "row").expect("qator");
    let v = b.rect_of(row).expect("qator");
    let (x, y) = (v.x + 10.0, v.y + v.h - 4.0);
    b.pointer_down(x, y);
    b.pointer_move(x + 50.0, y);
    b.pointer_up(x + 50.0, y);
    assert_eq!(b.scroll_x_of(row), 0.0);
    b.wheel_x(x, y, 30.0);
    assert_eq!(b.scroll_x_of(row), 30.0, "aylanish baribir ishlaydi");
}
