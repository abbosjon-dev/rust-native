//! `transform: rotate/scale/skew` — piksellar darajasida tekshiruv.

use nur::el;
use nur_native::{Headless, Options};

fn boxed(transform: &'static str) -> Option<Headless> {
    let h = Headless::new(&Options::new("t").ephemeral().size(300, 300), move || {
        el("div")
            .style("position", "absolute")
            .style("left", "100px")
            .style("top", "130px")
            .style("width", "100px")
            .style("height", "40px")
            .style("background", "rgb(255, 0, 0)")
            .style("transform", transform)
    })?;
    h.settle();
    Some(h)
}

fn red(h: &Headless, x: usize, y: usize) -> bool {
    let c = h.render();
    let p = c.px[y * c.w + x];
    (p >> 16) & 255 > 200 && (p >> 8) & 255 < 60
}

#[test]
fn rotate_quarter_turn_swaps_axes() {
    let Some(h) = boxed("none") else { return };
    // Markaz (150, 150): gorizontal to'rtburchak.
    assert!(red(&h, 190, 150) && !red(&h, 150, 190));
    let Some(h) = boxed("rotate(90deg)") else {
        return;
    };
    assert!(!red(&h, 190, 150), "aylantirilgandan keyin o'ngda yo'q");
    assert!(red(&h, 150, 190), "endi pastga cho'zilgan");
    assert!(red(&h, 150, 150));
}

#[test]
fn rotate_45_is_diamond() {
    let Some(h) = boxed("rotate(45deg)") else {
        return;
    };
    // Diagonal bo'ylab cho'zilgan: (150+28, 150+28) qizil, (150+40, 150) emas.
    assert!(red(&h, 178, 178));
    assert!(!red(&h, 190, 150));
}

#[test]
fn skew_x_slants_vertical_edges() {
    let Some(h) = boxed("skewX(45deg)") else {
        return;
    };
    // x' = x + tan(45°)·y (markazdan): yuqorisi chapga, pasti o'ngga siljiydi.
    assert!(red(&h, 86, 134) && !red(&h, 86, 166));
    assert!(red(&h, 214, 166) && !red(&h, 214, 134));
    assert!(red(&h, 150, 150));
}

#[test]
fn skew_y_and_rotate_combine() {
    let Some(h) = boxed("skewY(20deg)") else {
        return;
    };
    // y' = y + tan(20°)·x: o'ng uchi pastga (≈ +18 px), chap uchi yuqoriga.
    assert!(red(&h, 195, 180) && !red(&h, 105, 180));
    assert!(red(&h, 105, 120) && !red(&h, 195, 120));
    // skew(0) va rotate(0) — o'zgarishsiz.
    let Some(h) = boxed("rotate(0deg) skew(0deg, 0deg)") else {
        return;
    };
    assert!(red(&h, 101, 131) && red(&h, 199, 169) && !red(&h, 150, 175));
}

#[test]
fn scale_shrinks_around_center() {
    let Some(h) = boxed("scale(0.5)") else { return };
    assert!(red(&h, 150, 150));
    // 100 px → 50 px, markaz joyida: 125..175.
    assert!(red(&h, 130, 150));
    assert!(!red(&h, 120, 150), "chetlari markazga yaqinlashdi");
}

#[test]
#[ignore = "skrinshot: NUR_SHOTS=papka cargo test -- --ignored"]
fn rotated_card_screenshot() {
    let Ok(dir) = std::env::var("NUR_SHOTS") else {
        return;
    };
    let h = Headless::new(
        &Options::new("t").ephemeral().size(300, 300).scale(2.0),
        || {
            el("div")
                .style("position", "absolute")
                .style("left", "70px")
                .style("top", "110px")
                .style("width", "160px")
                .style("height", "80px")
                .style("border-radius", "16px")
                .style("background", "#5b5bd6")
                .style("color", "white")
                .style("box-shadow", "0 8px 24px rgba(0,0,0,.3)")
                .style("display", "flex")
                .style("align-items", "center")
                .style("justify-content", "center")
                .style("transform", "rotate(-15deg)")
                .child(nur::text("Salom, Nur!"))
        },
    )
    .unwrap();
    h.settle();
    h.save_png(&format!("{dir}/rotate.png")).unwrap();
}
