//! `transform-origin` va alohida `translate` / `scale` / `rotate` xossalari.

use nur::el;
use nur_native::{Headless, Options};

fn px(c: &nur_native::raster::Canvas, x: f32, y: f32) -> u32 {
    let k = c.w as f32 / 400.0;
    c.px[(y * k) as usize * c.w + (x * k) as usize] & 0xffffff
}

fn sq(extra: &[(&str, &str)]) -> nur::El {
    let mut e = el("div")
        .style("width", "100px")
        .style("height", "100px")
        .style("flex-shrink", "0")
        .style("background", "red");
    for (k, v) in extra {
        e = e.style(k, *v);
    }
    el("div")
        .style("width", "100px")
        .style("height", "100px")
        .child(e)
}

#[test]
fn origin_and_individual_transforms() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 100), || {
        el("div")
            .style("display", "flex")
            .style("background", "white")
            .child(sq(&[
                ("transform", "scale(0.5)"),
                ("transform-origin", "top left"),
            ]))
            .child(sq(&[("scale", "0.5")]))
            .child(sq(&[("scale", "0.5"), ("transform-origin", "100% 100%")]))
            .child(sq(&[("translate", "50px 0"), ("width", "50px")]))
    }) else {
        return;
    };
    h.settle();
    let c = h.render();
    let (white, red) = (0xffffff, 0xff0000);
    // 1: chap-yuqorida 50×50.
    assert_eq!(px(&c, 10.0, 10.0), red);
    assert_eq!(px(&c, 60.0, 10.0), white);
    assert_eq!(px(&c, 10.0, 60.0), white);
    // 2: markazda 25..75.
    assert_eq!(px(&c, 110.0, 10.0), white);
    assert_eq!(px(&c, 150.0, 50.0), red);
    assert_eq!(px(&c, 190.0, 90.0), white);
    // 3: o'ng-pastda 50..100.
    assert_eq!(px(&c, 240.0, 40.0), white);
    assert_eq!(px(&c, 280.0, 80.0), red);
    // 4: 50px o'ngga surilgan.
    assert_eq!(px(&c, 320.0, 50.0), white);
    assert_eq!(px(&c, 380.0, 50.0), red);
}
