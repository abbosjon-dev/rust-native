//! `clip-path`: circle, ellipse, inset, polygon — element va bolalari kesiladi.

use nur::el;
use nur_native::{Headless, Options};

fn px(c: &nur_native::raster::Canvas, x: f32, y: f32) -> u32 {
    let k = c.w as f32 / 400.0;
    c.px[(y * k) as usize * c.w + (x * k) as usize] & 0xffffff
}

fn sq(clip: &str) -> nur::El {
    el("div")
        .style("width", "100px")
        .style("height", "100px")
        .style("background", "red")
        .style("clip-path", clip)
        .child(
            el("div")
                .style("height", "100px")
                .style("background", "blue")
                .style("margin-left", "50px"),
        )
}

#[test]
fn clip_shapes() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 100), || {
        el("div")
            .style("display", "flex")
            .style("background", "white")
            .child(sq("circle(50%)"))
            .child(sq("inset(10px 20px round 5px)"))
            .child(sq("polygon(50% 0, 100% 100%, 0 100%)"))
            .child(sq("ellipse(50px 20px at 50% 50%)"))
    }) else {
        return;
    };
    h.settle();
    let c = h.render();
    let (white, red, blue) = (0xffffff, 0xff0000, 0x0000ff);
    // Doira: burchaklar oq, markaz chap — qizil, o'ng — ko'k (bola ham kesiladi).
    assert_eq!(px(&c, 3.0, 3.0), white);
    assert_eq!(px(&c, 97.0, 97.0), white);
    assert_eq!(px(&c, 30.0, 50.0), red);
    assert_eq!(px(&c, 70.0, 50.0), blue);
    // Inset: chetdan 20px — oq, ichida — rang.
    assert_eq!(px(&c, 110.0, 50.0), white);
    assert_eq!(px(&c, 130.0, 50.0), red);
    assert_eq!(px(&c, 150.0, 5.0), white);
    // Uchburchak: yuqori burchaklar oq, past o'rta — ko'k.
    assert_eq!(px(&c, 205.0, 10.0), white);
    assert_eq!(px(&c, 295.0, 10.0), white);
    assert_eq!(px(&c, 260.0, 90.0), blue);
    assert_eq!(px(&c, 240.0, 90.0), red);
    // Ellips: 20px balandlik — yuqori/past oq.
    assert_eq!(px(&c, 330.0, 20.0), white);
    assert_eq!(px(&c, 330.0, 50.0), red);
    assert_eq!(px(&c, 370.0, 50.0), blue);
    if let Ok(dir) = std::env::var("NUR_SHOTS") {
        h.save_png(&format!("{dir}/clip.png")).unwrap();
    }
}
