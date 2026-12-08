//! `border-style: dashed/dotted` va foizli `border-radius`.

use nur::el;
use nur_native::{Headless, Options};

fn render(style: &'static [(&'static str, &'static str)]) -> Option<Headless> {
    let h = Headless::new(&Options::new("t").ephemeral().size(140, 140), move || {
        let mut b = el("div")
            .attr("id", "b")
            .style("width", "100px")
            .style("height", "100px");
        for &(k, v) in style {
            b = b.style(k, v);
        }
        el("div")
            .style("background", "white")
            .style("padding", "20px")
            .child(b)
    })?;
    h.settle();
    Some(h)
}

fn dark(h: &Headless, x: usize, y: usize) -> bool {
    let c = h.render();
    c.px[y * c.w + x] & 0xff < 128
}

#[test]
fn dashed_has_gaps_solid_does_not() {
    let Some(solid) = render(&[("border", "2px solid black")]) else {
        return;
    };
    let dashed = render(&[("border", "2px dashed black")]).unwrap();
    // Yuqori chegara bo'ylab (y = 21) qora piksellar.
    let count = |h: &Headless| (20..120).filter(|&x| dark(h, x, 21)).count();
    assert_eq!(count(&solid), 100);
    let d = count(&dashed);
    assert!((35..=65).contains(&d), "chiziqcha va bo'shliq teng: {d}");
}

#[test]
fn percent_radius_makes_a_circle() {
    let Some(h) = render(&[("background", "black"), ("border-radius", "50%")]) else {
        return;
    };
    assert!(dark(&h, 70, 70), "markaz");
    assert!(!dark(&h, 23, 23), "burchak — bo'sh (doira)");
    assert!(dark(&h, 70, 21), "yuqori o'rta — ichida");
}

#[test]
fn per_side_border_colors() {
    let Some(h) = nur_native::Headless::new(
        &nur_native::Options::new("t").ephemeral().size(300, 120),
        || {
            nur::el("div")
                .style("display", "flex")
                .style("background", "white")
                .child(
                    nur::el("div")
                        .style("width", "100px")
                        .style("height", "100px")
                        .style("border", "10px solid")
                        .style("border-color", "red lime blue yellow")
                        .style("box-sizing", "border-box"),
                )
                .child(
                    nur::el("div")
                        .style("width", "100px")
                        .style("height", "100px")
                        .style("box-sizing", "border-box")
                        .style("border", "6px solid black")
                        .style("border-left-color", "red")
                        .style("border-radius", "20px"),
                )
        },
    ) else {
        return;
    };
    h.settle();
    let c = h.render();
    let k = c.w as f32 / 300.0;
    let px = |x: f32, y: f32| c.px[(y * k) as usize * c.w + (x * k) as usize] & 0xffffff;
    assert_eq!(px(50.0, 4.0), 0xff0000, "yuqori");
    assert_eq!(px(96.0, 50.0), 0x00ff00, "o'ng");
    assert_eq!(px(50.0, 96.0), 0x0000ff, "past");
    assert_eq!(px(4.0, 50.0), 0xffff00, "chap");
    assert_eq!(px(50.0, 50.0), 0xffffff, "ichi");
    assert_eq!(px(103.0, 50.0), 0xff0000, "ikkinchi: chap — qizil");
    assert_eq!(px(150.0, 3.0), 0x000000, "ikkinchi: yuqori — qora");
    assert_eq!(px(197.0, 50.0), 0x000000);
}

#[test]
fn outline_styles() {
    let Some(h) = nur_native::Headless::new(
        &nur_native::Options::new("t").ephemeral().size(300, 100),
        || {
            let bx = |st: &str| {
                nur::el("div")
                    .style("width", "60px")
                    .style("height", "60px")
                    .style("margin", "20px")
                    .style("outline-style", st)
                    .style("outline-width", "4px")
                    .style("outline-color", "red")
            };
            nur::el("div")
                .style("display", "flex")
                .style("background", "white")
                .child(bx("solid"))
                .child(bx("dashed"))
                .child(bx("double"))
        },
    ) else {
        return;
    };
    h.settle();
    let c = h.render();
    let k = c.w as f32 / 300.0;
    let red = |x: f32, y: f32| {
        let p = c.px[(y * k) as usize * c.w + (x * k) as usize];
        (p >> 16) & 255 > 200 && (p >> 8) & 255 < 80
    };
    // Yuqori chet bo'ylab (y = 18) qizil piksellar ulushi.
    let share = |x0: f32| (0..60).filter(|i| red(x0 + *i as f32, 18.0)).count();
    assert!(share(20.0) >= 58, "solid: {}", share(20.0));
    let dashed = share(120.0);
    assert!((20..50).contains(&dashed), "dashed: {dashed}");
    // double: tashqi (y=16.6) va ichki (y=19.3) halqalar, orasi (y=18) oq.
    assert!(red(250.0, 16.6) && red(250.0, 19.4) && !red(250.0, 18.0));
}
