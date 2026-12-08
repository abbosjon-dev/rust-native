//! `background-clip: text` + `-webkit-text-fill-color: transparent` — gradientli matn.

use nur::backend::Backend as _;
use nur::el;
use nur_native::{Headless, Options};

#[test]
fn gradient_text() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 120), || {
        el("div").child(el("h1").attr("id", "t").child("MMMMMMMM"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "body { margin: 0; background: white }
         h1 { margin: 0; font-size: 60px; display: inline-block;
              background: linear-gradient(to right, red, blue);
              -webkit-background-clip: text; background-clip: text;
              -webkit-text-fill-color: transparent; }",
    );
    h.settle();
    if std::env::var_os("NUR_SHOTS").is_some() {
        let _ = h.save_png("/tmp/clip_text.png");
    }
    let n = h.backend.find_by_attr("id", "t").expect("h1");
    let r = h.backend.rect_of(n).expect("ko'rinadi");
    let c = h.render();
    let k = c.w as f32 / 400.0;
    let (x0, x1) = ((r.x * k) as usize, ((r.x + r.w) * k) as usize);
    let (y0, y1) = ((r.y * k) as usize, ((r.y + r.h) * k) as usize);
    let (mut white, mut reds, mut blues, mut total) = (0, 0, 0, 0);
    let mid = (x0 + x1) / 2;
    for y in y0..y1 {
        for x in x0..x1 {
            let p = c.px[y * c.w + x];
            let (r, g, b) = ((p >> 16) & 255, (p >> 8) & 255, p & 255);
            total += 1;
            if r > 240 && g > 240 && b > 240 {
                white += 1;
            } else if r > 150 && b < 110 && g < 60 && x < mid {
                reds += 1;
            } else if b > 150 && r < 110 && g < 60 && x > mid {
                blues += 1;
            }
            assert!(
                r + b > 120,
                "qora harf chizilmagan (fill transparent): {x},{y}"
            );
        }
    }
    assert!(
        white * 10 > total * 3,
        "fon to'rtburchak emas: {white}/{total}"
    );
    assert!(
        reds > 200 && blues > 200,
        "chapda qizil, o'ngda ko'k: {reds} {blues}"
    );
}

#[test]
fn text_stroke() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 120), || {
        el("p")
            .style("font-size", "60px")
            .style("font-weight", "bold")
            .style("-webkit-text-fill-color", "transparent")
            .style("-webkit-text-stroke", "3px rgb(255, 0, 0)")
            .child("HO")
    }) else {
        return;
    };
    h.settle();
    let c = h.render();
    let (mut red, mut other) = (0, 0);
    for p in &c.px {
        let (r, g, b) = ((p >> 16) & 255, (p >> 8) & 255, p & 255);
        if r > 200 && g < 80 && b < 80 {
            red += 1;
        } else if r < 150 && g < 150 && b < 150 {
            other += 1;
        }
    }
    // Faqat qizil chiziq (ichi bo'sh, qora to'ldirish yo'q).
    assert!(red > 300, "{red}");
    assert!(other < red / 10, "{other} {red}");
}
