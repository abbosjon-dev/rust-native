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

#[test]
fn italic_is_slanted() {
    // Bir xil matn: oddiy va <em>. Qiya harflarning yuqori qismi o'ngga surilgan.
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(200, 100), || {
        el("div")
            .style("background", "white")
            .style("color", "black")
            .style("font-size", "40px")
            .style("line-height", "50px")
            .child(el("div").child("l"))
            .child(el("div").child(el("em").child("l")))
    }) else {
        return;
    };
    h.settle();
    let c = h.render();
    // Har qatorda: eng chapdagi qora piksel x (yuqori va pastki qismda).
    let left = |y: usize| (0..c.w).find(|&x| c.px[y * c.w + x] & 0xff < 100);
    let (top_n, bot_n) = (left(15).unwrap(), left(38).unwrap());
    let (top_i, bot_i) = (left(65).unwrap(), left(88).unwrap());
    assert!(top_n.abs_diff(bot_n) <= 1, "oddiy — tik: {top_n} {bot_n}");
    assert!(
        top_i >= bot_i + 3,
        "qiya — yuqorisi o'ngda: {top_i} {bot_i}"
    );
}

#[test]
fn text_shadow_offset_and_blur() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(200, 100), || {
        el("div")
            .style("background", "white")
            .style("color", "black")
            .style("font-size", "30px")
            .style("line-height", "50px")
            .child(
                el("div")
                    .style("text-shadow", "4px 4px 0 #ff0000")
                    .child("I"),
            )
            .child(
                el("div")
                    .style("text-shadow", "0 0 8px rgba(0, 0, 255, 1)")
                    .child("I"),
            )
    }) else {
        return;
    };
    h.settle();
    let c = h.render();
    let px = |x: usize, y: usize| {
        let p = c.px[y * c.w + x];
        ((p >> 16) & 255, (p >> 8) & 255, p & 255)
    };
    let red = (0..50)
        .flat_map(|y| (0..60).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let (r, g, b) = px(x, y);
            r > 200 && g < 80 && b < 80
        });
    assert!(red.count() > 10, "qizil soya o'ngda/pastda ko'rinadi");
    // Xira ko'k soya: harfdan uzoqroqda ham ko'kish piksellar.
    let blue = (50..100)
        .flat_map(|y| (0..60).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let (r, _, b) = px(x, y);
            b > r + 20
        });
    assert!(blue.count() > 30, "xira ko'k hale");
}

#[test]
fn font_family_monospace_and_serif() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 200), || {
        let span = |id: &'static str, fam: &'static str, t: &'static str| {
            el("div").child(
                el("span")
                    .attr("id", id)
                    .style("display", "inline-block")
                    .style("font-family", fam)
                    .child(t),
            )
        };
        el("div")
            .style("font-size", "20px")
            .child(span("mi", "monospace", "iiiiii"))
            .child(span("mm", "monospace", "mmmmmm"))
            .child(span("si", "sans-serif", "iiiiii"))
            .child(span("sm", "sans-serif", "mmmmmm"))
            .child(span("se", "Georgia, serif", "mmmmmm"))
            .child(
                el("div").child(
                    el("code")
                        .attr("id", "code")
                        .style("display", "inline-block")
                        .child("mmmmmm"),
                ),
            )
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    let w = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap().w;
    if (w("mm") - w("sm")).abs() < 0.01 || (w("se") - w("sm")).abs() < 0.01 {
        eprintln!("tizimda mono/serif shrift yo'q — test o'tkazib yuborildi");
        return;
    }
    assert!(
        (w("mi") - w("mm")).abs() < 0.5,
        "monospace: i va m eni teng"
    );
    assert!(w("sm") > w("si") * 2.0, "sans: m ancha keng");
    assert!((w("se") - w("sm")).abs() > 1.0, "serif — boshqa shrift");
    assert!(w("code") < w("mm"), "<code> — mono, 13/16 o'lcham");
}

#[test]
fn decoration_styles() {
    let Some(h) = nur_native::Headless::new(
        &nur_native::Options::new("t").ephemeral().size(240, 240),
        || {
            let line = |st: &str, id: &str| {
                nur::el("p").style("margin", "0 0 8px 0").child(
                    nur::el("span")
                        .attr("id", id)
                        .style("display", "inline-block")
                        .style("text-decoration", format!("underline {st} red"))
                        .style("font-size", "20px")
                        .child("Matn chiziq"),
                )
            };
            nur::el("div")
                .style("background", "white")
                .child(line("solid", "s"))
                .child(line("double", "d"))
                .child(line("dotted", "o"))
                .child(line("dashed", "a"))
                .child(line("wavy", "w"))
        },
    ) else {
        return;
    };
    h.settle();
    if let Ok(dir) = std::env::var("NUR_SHOTS") {
        h.save_png(&format!("{dir}/deco-styles.png")).unwrap();
    }
    let c = h.render();
    let b = &h.backend;
    let k = c.w as f32 / 240.0;
    // Har satr ostidagi qizil piksellar: tur bo'yicha qatorlar soni va uzilishlar.
    let red_rows = |id: &str| {
        let r = b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
        let (x0, x1) = ((r.x * k) as usize, ((r.x + r.w) * k) as usize);
        let (y0, y1) = ((r.y * k) as usize, ((r.y + r.h + 6.0) * k) as usize);
        let is_red = |p: u32| (p >> 16) & 255 > 180 && (p >> 8) & 255 < 90;
        let rows: Vec<usize> = (y0..y1.min(c.h))
            .map(|y| (x0..x1).filter(|&x| is_red(c.px[y * c.w + x])).count())
            .collect();
        (
            rows.iter().filter(|n| **n > 0).count(),
            *rows.iter().max().unwrap(),
            x1 - x0,
        )
    };
    let (solid_h, solid_w, full) = red_rows("s");
    assert!(
        solid_w * 10 >= full * 9,
        "solid — butun eni: {solid_w}/{full}"
    );
    let (double_h, _, _) = red_rows("d");
    assert!(
        double_h > solid_h,
        "double — ikki chiziq: {double_h} vs {solid_h}"
    );
    let (_, dotted_w, _) = red_rows("o");
    assert!(
        dotted_w * 10 < full * 7,
        "dotted — uzilishlar: {dotted_w}/{full}"
    );
    let (_, dashed_w, _) = red_rows("a");
    assert!(
        dashed_w * 10 < full * 8 && dashed_w > dotted_w,
        "dashed: {dashed_w}"
    );
    let (wavy_h, _, _) = red_rows("w");
    assert!(wavy_h > solid_h + 1, "wavy — balandroq: {wavy_h}");
}
