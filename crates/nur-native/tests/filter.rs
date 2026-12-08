//! CSS `filter`: rang matritsasi element chizgan piksellarga qo'llanadi.

use nur::el;
use nur_native::{Headless, Options};

fn px(h: &Headless, x: usize, y: usize) -> (u32, u32, u32) {
    let c = h.render();
    let p = c.px[y * c.w + x];
    ((p >> 16) & 255, (p >> 8) & 255, p & 255)
}

fn square(filter: &'static str) -> Option<Headless> {
    let h = Headless::new(&Options::new("t").ephemeral().size(100, 100), move || {
        el("div")
            .style("background", "rgb(0, 0, 255)")
            .style("padding", "20px")
            .child(
                el("div")
                    .style("width", "40px")
                    .style("height", "40px")
                    .style("background", "rgb(255, 0, 0)")
                    .style("filter", filter),
            )
    })?;
    h.settle();
    Some(h)
}

#[test]
fn grayscale_invert_and_opacity() {
    let Some(h) = square("grayscale(1)") else {
        return;
    };
    let (r, g, b) = px(&h, 40, 40);
    assert!(
        r == g && g == b && (50..60).contains(&r),
        "kulrang: {r} {g} {b}"
    );
    assert_eq!(px(&h, 5, 5), (0, 0, 255), "ota foni o'zgarmaydi");

    let h = square("invert(100%)").unwrap();
    assert_eq!(px(&h, 40, 40), (0, 255, 255));

    let h = square("opacity(0.5)").unwrap();
    let (r, _, b) = px(&h, 40, 40);
    assert!(
        r.abs_diff(128) <= 2 && b.abs_diff(127) <= 2,
        "yarim shaffof: {r} {b}"
    );

    let h = square("brightness(0.5) contrast(2)").unwrap();
    // 1.0*0.5 = 0.5 → contrast 2: 0.5*2 - 0.5 = 0.5.
    assert!(px(&h, 40, 40).0.abs_diff(128) <= 1);
}

#[test]
fn blur_and_drop_shadow() {
    let Some(h) = square("blur(4px)") else {
        return;
    };
    // Chet silliq: qizil quti chegarasidan tashqarida ham qizg'ish, ichkarida ham ko'kish.
    let (r_out, _, _) = px(&h, 17, 40);
    let (r_in, _, b_in) = px(&h, 22, 40);
    assert!(r_out > 20, "tashqariga yoyildi: {r_out}");
    assert!(
        b_in > 20 && r_in < 250,
        "ichkarisi aralashgan: {r_in} {b_in}"
    );
    assert_eq!(px(&h, 40, 40), (255, 0, 0), "markaz o'zgarmaydi");

    let h = square("drop-shadow(6px 6px 0 rgb(0, 255, 0))").unwrap();
    assert_eq!(px(&h, 40, 40), (255, 0, 0), "element ustida");
    assert_eq!(px(&h, 63, 63), (0, 255, 0), "soya o'ngda-pastda");
    assert_eq!(px(&h, 17, 40), (0, 0, 255), "chapda soya yo'q");
}
