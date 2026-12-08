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
