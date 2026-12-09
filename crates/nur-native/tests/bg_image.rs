//! `background-image: url(...)` (rastr), `background-size: cover|contain|px`, `background-repeat`.

use nur::el;
use nur_native::{Headless, Options};

fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for ch in data.chunks(3) {
        let n = (u32::from(ch[0]) << 16)
            | (u32::from(*ch.get(1).unwrap_or(&0)) << 8)
            | u32::from(*ch.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= ch.len() {
                out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// 2×2: chap — qizil, o'ng — ko'k.
fn url() -> String {
    let rgba = [
        255, 0, 0, 255, 0, 0, 255, 255, 255, 0, 0, 255, 0, 0, 255, 255,
    ];
    format!(
        "url(data:image/png;base64,{})",
        b64(&nur_native::png::encode_rgba(2, 2, &rgba))
    )
}

fn px(c: &nur_native::raster::Canvas, x: f32, y: f32) -> u32 {
    let k = c.w as f32 / 400.0;
    c.px[(y * k) as usize * c.w + (x * k) as usize] & 0xffffff
}

#[test]
fn raster_backgrounds() {
    let u = url();
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 100), move || {
        let bx = |bg: String| {
            el("div")
                .style("width", "100px")
                .style("height", "50px")
                .style("background", bg)
        };
        el("div")
            .style("display", "flex")
            .style("background", "white")
            // Takrorlanadi: 20px plitkalar.
            .child(bx(format!("{u} 0 0 / 20px 20px")))
            // Bir marta, 20px, markazda.
            .child(bx(format!("{u} center / 20px 20px no-repeat")))
            // cover: 100×100 ga cho'zilib, 50 balandlikda kesiladi.
            .child(bx(format!("{u} center / cover no-repeat")))
            // contain: 50×50, chapda.
            .child(bx(format!("{u} left / contain no-repeat")))
    }) else {
        return;
    };
    h.settle();
    let c = h.render();
    let (white, red, blue) = (0xffffff, 0xff0000, 0x0000ff);
    let close = |a: u32, b: u32| {
        (0..3).all(|i| ((a >> (8 * i)) & 255).abs_diff((b >> (8 * i)) & 255) <= 24)
    };
    assert!(
        close(px(&c, 5.0, 5.0), red),
        "{}, {}: {:06x}",
        5.0,
        5.0,
        px(&c, 5.0, 5.0)
    );
    assert!(
        close(px(&c, 15.0, 5.0), blue),
        "{}, {}: {:06x}",
        15.0,
        5.0,
        px(&c, 15.0, 5.0)
    );
    assert!(
        close(px(&c, 25.0, 45.0), red),
        "{}, {}: {:06x}",
        25.0,
        45.0,
        px(&c, 25.0, 45.0)
    );
    assert!(
        close(px(&c, 95.0, 45.0), blue),
        "{}, {}: {:06x}",
        95.0,
        45.0,
        px(&c, 95.0, 45.0)
    );
    assert!(
        close(px(&c, 105.0, 25.0), white),
        "{}, {}: {:06x}",
        105.0,
        25.0,
        px(&c, 105.0, 25.0)
    );
    assert!(
        close(px(&c, 145.0, 25.0), red),
        "{}, {}: {:06x}",
        145.0,
        25.0,
        px(&c, 145.0, 25.0)
    );
    assert!(
        close(px(&c, 155.0, 25.0), blue),
        "{}, {}: {:06x}",
        155.0,
        25.0,
        px(&c, 155.0, 25.0)
    );
    assert!(
        close(px(&c, 195.0, 25.0), white),
        "{}, {}: {:06x}",
        195.0,
        25.0,
        px(&c, 195.0, 25.0)
    );
    assert!(
        close(px(&c, 205.0, 5.0), red),
        "{}, {}: {:06x}",
        205.0,
        5.0,
        px(&c, 205.0, 5.0)
    );
    assert!(
        close(px(&c, 295.0, 45.0), blue),
        "{}, {}: {:06x}",
        295.0,
        45.0,
        px(&c, 295.0, 45.0)
    );
    assert!(
        close(px(&c, 305.0, 25.0), red),
        "{}, {}: {:06x}",
        305.0,
        25.0,
        px(&c, 305.0, 25.0)
    );
    assert!(
        close(px(&c, 345.0, 25.0), blue),
        "{}, {}: {:06x}",
        345.0,
        25.0,
        px(&c, 345.0, 25.0)
    );
    assert!(
        close(px(&c, 370.0, 25.0), white),
        "{}, {}: {:06x}",
        370.0,
        25.0,
        px(&c, 370.0, 25.0)
    );
}

#[test]
fn image_rendering_pixelated_keeps_hard_edges() {
    let mk = |pix: bool| {
        let u = url();
        Headless::new(&Options::new("t").ephemeral().size(400, 200), move || {
            let d = el("div")
                .style("width", "100px")
                .style("height", "100px")
                .style("background", format!("{u} 0 0 / 100px 100px"));
            if pix {
                d.style("image-rendering", "pixelated")
            } else {
                d
            }
        })
    };
    let (Some(smooth), Some(sharp)) = (mk(false), mk(true)) else {
        return;
    };
    smooth.settle();
    sharp.settle();
    let (a, b) = (smooth.render(), sharp.render());
    assert_eq!(px(&b, 45.0, 50.0), 0xff0000);
    assert_eq!(px(&b, 55.0, 50.0), 0x0000ff);
    assert_ne!(px(&a, 45.0, 50.0), 0xff0000, "silliq rejimda aralash rang");
}

#[test]
fn image_set_picks_highest_density() {
    let green = format!(
        "url(data:image/png;base64,{})",
        b64(&nur_native::png::encode_rgba(1, 1, &[0, 255, 0, 255]))
    );
    let u = url();
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 100), move || {
        el("div")
            .style("width", "100px")
            .style("height", "100px")
            .style("background-image", format!("image-set({green} 1x, {u} 2x)"))
            .style("background-size", "100px 100px")
    }) else {
        return;
    };
    h.settle();
    let c = h.render();
    assert_eq!(px(&c, 10.0, 50.0), 0xff0000);
}
