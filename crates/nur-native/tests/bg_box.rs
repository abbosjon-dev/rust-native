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
