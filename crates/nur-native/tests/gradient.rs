//! Gradientlar: ko'p to'xtashli linear, burchakka, radial, conic, repeating.

use nur::el;
use nur_native::{Headless, Options};

fn px(c: &nur_native::raster::Canvas, x: f32, y: f32) -> (u32, u32, u32) {
    let k = c.w as f32 / 400.0;
    let p = c.px[(y * k) as usize * c.w + (x * k) as usize];
    ((p >> 16) & 255, (p >> 8) & 255, p & 255)
}

fn near(a: (u32, u32, u32), b: (u32, u32, u32), tol: u32) -> bool {
    a.0.abs_diff(b.0) <= tol && a.1.abs_diff(b.1) <= tol && a.2.abs_diff(b.2) <= tol
}

fn boxed(bg: &str) -> nur::El {
    el("div")
        .style("width", "100px")
        .style("height", "100px")
        .style("background", bg)
}

#[test]
fn gradients() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 200), || {
        el("div")
            .style("display", "flex")
            .style("flex-wrap", "wrap")
            .child(boxed("linear-gradient(to right, red, lime 50%, blue)"))
            .child(boxed(
                "linear-gradient(to bottom right, black 50%, white 50%)",
            ))
            .child(boxed(
                "radial-gradient(circle closest-side, red, red 50%, blue 50%)",
            ))
            .child(boxed(
                "conic-gradient(red 0 25%, lime 0 50%, blue 0 75%, yellow 0)",
            ))
            .child(boxed(
                "repeating-linear-gradient(90deg, black 0 10px, white 10px 20px)",
            ))
            .child(boxed("linear-gradient(0.25turn, rgb(0 0 0), white)"))
    }) else {
        return;
    };
    h.settle();
    let c = h.render();
    // 1: chap — qizil, o'rta — yashil, o'ng — ko'k.
    assert!(near(px(&c, 1.0, 50.0), (255, 0, 0), 12));
    assert!(
        near(px(&c, 50.0, 50.0), (0, 255, 0), 12),
        "{:?}",
        px(&c, 50.0, 50.0)
    );
    assert!(near(px(&c, 98.0, 50.0), (0, 0, 255), 12));
    // 2: diagonaldan yuqori-chap — qora, past-o'ng — oq.
    assert!(near(px(&c, 120.0, 20.0), (0, 0, 0), 4));
    assert!(near(px(&c, 180.0, 80.0), (255, 255, 255), 4));
    // 3: markaz — qizil, chet — ko'k.
    assert!(near(px(&c, 250.0, 50.0), (255, 0, 0), 4));
    assert!(near(px(&c, 250.0, 10.0), (0, 0, 255), 4));
    assert!(near(px(&c, 205.0, 95.0), (0, 0, 255), 4));
    // 4: konus — soat yo'nalishida: yuqori-o'ng qizil, past-o'ng yashil, past-chap ko'k, yuqori-chap sariq.
    assert!(near(px(&c, 375.0, 25.0), (255, 0, 0), 4));
    assert!(near(px(&c, 375.0, 75.0), (0, 255, 0), 4));
    assert!(near(px(&c, 325.0, 75.0), (0, 0, 255), 4));
    assert!(near(px(&c, 325.0, 25.0), (255, 255, 0), 4));
    // 5: har 10px — qora/oq yo'llar.
    assert!(near(px(&c, 5.0, 150.0), (0, 0, 0), 4));
    assert!(near(px(&c, 15.0, 150.0), (255, 255, 255), 4));
    assert!(near(px(&c, 45.0, 150.0), (0, 0, 0), 4));
    assert!(near(px(&c, 55.0, 150.0), (255, 255, 255), 4));
    // 6: 0.25turn = 90deg — chapdan o'ngga.
    let (l, r) = (px(&c, 102.0, 150.0), px(&c, 198.0, 150.0));
    assert!(l.0 < 20 && r.0 > 235, "{l:?} {r:?}");
    if let Ok(dir) = std::env::var("NUR_SHOTS") {
        h.save_png(&format!("{dir}/gradient.png")).unwrap();
    }
}
