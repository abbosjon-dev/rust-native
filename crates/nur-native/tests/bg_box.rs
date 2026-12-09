//! `background-clip: padding-box | content-box` va `background-origin`.

use nur::el;
use nur_native::{Headless, Options};

fn red_span(css: &'static str) -> Option<(usize, usize)> {
    let h = Headless::new(&Options::new("t").ephemeral().size(200, 100), move || {
        el("div").child(
            el("div")
                .style("width", "100px")
                .style("height", "60px")
                .style("padding", "10px")
                .style("border", "5px solid rgba(0,0,0,0)")
                .style("background", css),
        )
    })?;
    h.settle();
    let c = h.render();
    let k = c.w / 200;
    let y = 30 * k;
    let xs: Vec<usize> = (0..c.w)
        .filter(|&x| {
            let p = c.px[y * c.w + x];
            (p >> 16) & 255 > 200 && (p >> 8) & 255 < 60 && p & 255 < 60
        })
        .collect();
    Some((*xs.first()? / k, (xs[xs.len() - 1] + 1) / k))
}

#[test]
fn background_clip_boxes() {
    let Some(border) = red_span("red") else {
        return;
    };
    // nur: standart `box-sizing: border-box` — 100px tashqi en.
    assert_eq!(border.1 - border.0, 100);
    let pad = red_span("red padding-box").unwrap();
    assert_eq!((pad.0 - border.0, pad.1 - pad.0), (5, 90));
    let content = red_span("red content-box").unwrap();
    assert_eq!((content.0 - border.0, content.1 - content.0), (15, 70));
    // origin: gradient kontent qutisida; clip — chegara qutisi (ikkinchi kalit so'z).
    assert!(red_span("linear-gradient(red, red)").is_some());
    let g = red_span("linear-gradient(red, red) content-box border-box").unwrap();
    assert_eq!(g.1 - g.0, 100);
}

#[test]
fn border_image_gradient() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(200, 100), || {
        el("div").child(
            el("div")
                .style("width", "100px")
                .style("height", "60px")
                .style("border", "10px solid black")
                .style("border-image", "linear-gradient(to right, red, red) 1"),
        )
    }) else {
        return;
    };
    h.settle();
    let c = h.render();
    let k = c.w / 200;
    let px = |x: usize, y: usize| c.px[y * k * c.w + x * k] & 0xffffff;
    assert_eq!(px(5, 30) >> 16, 0xff, "chap chegara qizil");
    assert_ne!(px(50, 30), 0x000000, "ichi qora emas");
    assert!(px(50, 30) & 0xffff > 0x8080, "ichi fon rangi");
}

#[test]
fn background_fixed() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(200, 400), || {
        let bx = |id: &str| {
            el("div").attr("id", id).style("height", "50px").style(
                "background",
                "linear-gradient(rgb(255,0,0), rgb(0,0,255)) fixed",
            )
        };
        el("div")
            .child(bx("a"))
            .child(el("div").style("height", "250px"))
            .child(bx("b"))
    }) else {
        return;
    };
    h.settle();
    let c = h.render();
    let k = c.w / 200;
    let px = |y: usize| c.px[(y * k) * c.w + 100 * k];
    let (a, b) = (px(5), px(305));
    // Gradient ko'rinish oynasi bo'ylab: yuqoridagi quti qizil, pastdagi ko'k.
    assert!((a >> 16) & 255 > 200 && a & 255 < 60, "{a:06x}");
    assert!(b & 255 > (b >> 16) & 255, "{b:06x}");
}

#[test]
fn layered_backgrounds() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(200, 100), || {
        el("div").child(
            el("div")
                .style("width", "100px")
                .style("height", "50px")
                .style(
                    "background",
                    "linear-gradient(to right, rgb(255,0,0) 50%, transparent 50%), \
                     linear-gradient(rgb(0,0,255), rgb(0,0,255)), white",
                ),
        )
    }) else {
        return;
    };
    h.settle();
    let c = h.render();
    let k = c.w / 200;
    let px = |x: usize, y: usize| c.px[(y * k) * c.w + x * k] & 0xffffff;
    // Chap yarmi — ustki qatlam (qizil), o'ng yarmi — pastki qatlam (ko'k).
    assert_eq!(px(20, 25), 0xff0000);
    assert_eq!(px(80, 25), 0x0000ff);
}

#[test]
fn background_blend_multiply() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(200, 100), || {
        el("div").child(
            el("div")
                .style("width", "100px")
                .style("height", "50px")
                .style("background-color", "rgb(255, 255, 0)")
                .style(
                    "background-image",
                    "linear-gradient(rgb(255, 0, 255), rgb(255, 0, 255))",
                )
                .style("background-blend-mode", "multiply"),
        )
    }) else {
        return;
    };
    h.settle();
    let c = h.render();
    let k = c.w / 200;
    // Sariq × pushti = qizil.
    assert_eq!(c.px[(25 * k) * c.w + 50 * k] & 0xffffff, 0xff0000);
}

#[test]
fn corner_shape_variants() {
    let red_at = |shape: &'static str, x: f32, y: f32| {
        let h = nur_native::Headless::new(
            &nur_native::Options::new("t").ephemeral().size(200, 150),
            move || {
                nur::el("div")
                    .style("width", "100px")
                    .style("height", "100px")
                    .style("background", "rgb(255,0,0)")
                    .style("border-radius", "30px")
                    .style("corner-shape", shape)
            },
        )?;
        h.settle();
        let c = h.render();
        let k = c.w as f32 / 200.0;
        let p = c.px[(y * k) as usize * c.w + (x * k) as usize] & 0xffffff;
        Some(p == 0xff0000)
    };
    let Some(true) = red_at("round", 12.0, 12.0) else {
        return;
    };
    assert_eq!(red_at("bevel", 12.0, 12.0), Some(false));
    assert_eq!(red_at("bevel", 20.0, 20.0), Some(true));
    assert_eq!(red_at("notch", 25.0, 25.0), Some(false));
    assert_eq!(red_at("round", 20.0, 20.0), Some(true));
    assert_eq!(red_at("scoop", 20.0, 20.0), Some(false));
    assert_eq!(red_at("scoop", 28.0, 28.0), Some(true));
    assert_eq!(red_at("round", 8.0, 8.0), Some(false));
    assert_eq!(red_at("squircle", 8.0, 8.0), Some(true));
    assert_eq!(red_at("square", 2.0, 2.0), Some(true));
}

#[test]
fn mask_size_position_repeat() {
    let sq = "url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 10'%3E%3Cpath d='M0 0H10V10H0Z'/%3E%3C/svg%3E\")";
    let red_at = |mask: String, pts: &'static [(f32, f32)]| {
        let h = nur_native::Headless::new(
            &nur_native::Options::new("t").ephemeral().size(200, 100),
            move || {
                nur::el("div")
                    .style("width", "100px")
                    .style("height", "40px")
                    .style("background", "rgb(255,0,0)")
                    .style("mask", mask.clone())
            },
        )?;
        h.settle();
        let c = h.render();
        let k = c.w as f32 / 200.0;
        Some(
            pts.iter()
                .map(|(x, y)| {
                    c.px[(y * k) as usize * c.w + (x * k) as usize] & 0xffffff == 0xff0000
                })
                .collect::<Vec<_>>(),
        )
    };
    let pts: &[(f32, f32)] = &[(5.0, 5.0), (95.0, 5.0), (5.0, 30.0)];
    let Some(a) = red_at(format!("{sq} left top / 10px no-repeat"), pts) else {
        return;
    };
    assert_eq!(a, [true, false, false]);
    let b = red_at(format!("{sq} left top / 10px repeat-x"), pts).unwrap();
    assert_eq!(b, [true, true, false]);
    let c = red_at(
        format!("{sq} right bottom / 10px no-repeat"),
        &[(95.0, 35.0), (5.0, 5.0)],
    )
    .unwrap();
    assert_eq!(c, [true, false]);
}
