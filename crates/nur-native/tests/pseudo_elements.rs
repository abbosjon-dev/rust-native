//! `li::marker` (rang, `content`) va `::first-letter`.

use nur::backend::Backend as _;
use nur::el;
use nur_native::{Headless, Options};

fn reds(h: &Headless, x0: f32, y0: f32, x1: f32, y1: f32) -> usize {
    let c = h.render();
    let k = c.w as f32 / 300.0;
    let mut n = 0;
    for y in (y0 * k) as usize..(y1 * k) as usize {
        for x in (x0 * k) as usize..(x1 * k) as usize {
            let p = c.px[y * c.w + x];
            let (r, g, b) = ((p >> 16) & 255, (p >> 8) & 255, p & 255);
            if r > 180 && g < 90 && b < 90 {
                n += 1;
            }
        }
    }
    n
}

#[test]
fn marker_style_and_content() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 200), || {
        el("div")
            .child(
                el("ul")
                    .child(el("li").child("bir"))
                    .child(el("li").attr("class", "x").child("ikki")),
            )
            .child(el("ol").child(el("li").child("uch")))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "body { margin: 0; background: white; color: black }
         ul li::marker { color: red; }
         li.x::marker { content: '→ '; }
         ol li::marker { color: red; font-weight: bold }",
    );
    h.settle();
    if std::env::var_os("NUR_SHOTS").is_some() {
        let _ = h.save_png("/tmp/marker.png");
    }
    // Markerlar ro'yxat chap chetida (padding 40px) — qizil.
    assert!(reds(&h, 0.0, 0.0, 40.0, 200.0) > 20, "qizil marker");
    // Matn qora qoladi.
    assert_eq!(
        reds(&h, 40.0, 0.0, 300.0, 200.0),
        0,
        "matn rangsiz o'zgarmagan"
    );
}

#[test]
fn first_letter() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 200), || {
        el("div")
            .child(el("p").attr("id", "p").child("«Salom» dunyo"))
            .child(el("span").child("inline — tegmaydi"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "body { margin: 0; background: white; color: black }
         p { margin: 0 }
         p::first-letter, span::first-letter { color: red; font-size: 40px }",
    );
    h.settle();
    let t = h.backend.painted_text();
    assert!(t.contains("«Salom» dunyo"), "matn butun: {t}");
    let p = h.backend.find_by_attr("id", "p").expect("p");
    let r = h.backend.rect_of(p).expect("p");
    assert!(r.h > 40.0, "katta harf qatorni balandlatadi: {r:?}");
    let red = reds(&h, 0.0, 0.0, 300.0, r.h);
    assert!(red > 100, "«S qizil: {red}");
    // Faqat boshidagi bo'lak: "alom»" qora — o'ng yarmida qizil yo'q.
    assert_eq!(reds(&h, 60.0, 0.0, 300.0, 200.0), 0);
}
