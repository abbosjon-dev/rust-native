//! `text-decoration`: underline / overline / line-through, qalinlik va rang.

use nur::el;
use nur_native::{Headless, Options};

/// Matn qutisi ichida (x bo'yicha) shu rangdagi piksellar bo'lgan qatorlar.
fn rows_with(h: &Headless, id: &str, want: impl Fn(u32, u32, u32) -> bool) -> Vec<usize> {
    let b = &h.backend;
    let r = b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    let c = h.render();
    // Chiziq — shu qutidagi uzun gorizontal qator (harflar ichida bunday yo'q).
    (r.y as usize..(r.y + r.h) as usize)
        .filter(|&y| {
            (0..c.w)
                .filter(|&x| {
                    let p = c.px[y * c.w + x];
                    want((p >> 16) & 255, (p >> 8) & 255, p & 255)
                })
                .count()
                > 30
        })
        .collect()
}

#[test]
fn lines_thickness_and_color() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 200), || {
        el("div")
            .style("background", "white")
            .style("color", "black")
            .style("font-size", "20px")
            .child(
                el("div").child(
                    el("span")
                        .attr("id", "u")
                        .style("display", "inline-block")
                        .style("text-decoration", "underline 3px rgb(255, 0, 0)")
                        .child("Salom"),
                ),
            )
            .child(
                el("div").child(
                    el("u")
                        .attr("id", "plain")
                        .style("display", "inline-block")
                        .child("Salom"),
                ),
            )
            .child(
                el("div").child(
                    el("span")
                        .attr("id", "s")
                        .style("display", "inline-block")
                        .style("text-decoration-line", "line-through")
                        .style("text-decoration-color", "#0000ff")
                        .style("text-decoration-thickness", "2px")
                        .child("Salom"),
                ),
            )
    }) else {
        return;
    };
    h.settle();
    let red = rows_with(&h, "u", |r, g, b| r > 200 && g < 60 && b < 60);
    assert_eq!(red.len(), 3, "3px qizil chiziq: {red:?}");
    let ur = h
        .backend
        .rect_of(h.backend.find_by_attr("id", "u").unwrap())
        .unwrap();
    assert!(
        red[0] as f32 > ur.y + ur.h * 0.6,
        "chiziq matn ostida: {red:?} {ur:?}"
    );

    let black = rows_with(&h, "plain", |r, g, b| r < 40 && g < 40 && b < 40);
    assert!(!black.is_empty(), "<u> — standart tagiga chiziq");

    let blue = rows_with(&h, "s", |r, g, b| b > 200 && r < 60 && g < 60);
    assert_eq!(blue.len(), 2, "2px ko'k chiziq: {blue:?}");
    let sr = h
        .backend
        .rect_of(h.backend.find_by_attr("id", "s").unwrap())
        .unwrap();
    let mid = blue[0] as f32 - sr.y;
    assert!(
        mid > sr.h * 0.3 && mid < sr.h * 0.75,
        "o'rtasidan: {mid} {sr:?}"
    );
}
