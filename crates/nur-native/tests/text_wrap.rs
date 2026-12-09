//! Qatorga bo'lish: yumshoq defis (`&shy;`, `hyphens`), `<wbr>`, `word-break: break-all`,
//! `text-wrap: balance`, `text-align-last`, `tab-size`.

use nur::backend::Backend as _;
use nur::el;
use nur_native::{Headless, Options};

fn page(css: &str, view: impl Fn() -> nur::El + 'static) -> Option<Headless> {
    let h = Headless::new(&Options::new("t").ephemeral().size(400, 400), view)?;
    h.backend
        .add_stylesheet(&format!("body {{ margin: 0; font-size: 16px }} {css}"));
    h.settle();
    Some(h)
}

fn lines(h: &Headless) -> Vec<String> {
    h.backend
        .painted_text()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn soft_hyphen() {
    let word = "Muvaffaqiyat\u{ad}siz\u{ad}liklarimiz\u{ad}dan";
    let Some(h) = page("p { width: 150px }", move || {
        el("div").child(el("p").child(word))
    }) else {
        return;
    };
    let l = lines(&h);
    assert!(l.len() >= 2, "{l:?}");
    assert!(l[0].ends_with('-'), "qator defis bilan tugaydi: {l:?}");
    assert_eq!(l.concat().replace('-', ""), word.replace('\u{ad}', ""));
    let Some(h) = page("p { width: 150px; hyphens: none }", move || {
        el("div").child(el("p").child(word))
    }) else {
        return;
    };
    assert!(!h.backend.painted_text().contains('-'), "hyphens: none");
}

#[test]
fn wbr_and_break_all() {
    let Some(h) = page("p { width: 120px }", || {
        el("div").child(
            el("p")
                .child("bir.ikki.uch.")
                .child(el("wbr"))
                .child("tort.besh.olti"),
        )
    }) else {
        return;
    };
    let l = lines(&h);
    assert_eq!(
        l,
        vec!["bir.ikki.uch.", "tort.besh.olti"],
        "<wbr> da uziladi"
    );
    let Some(h) = page("p { width: 100px; word-break: break-all }", || {
        el("div").child(el("p").child("ab cdefghijklmnopqrstuvwxyz"))
    }) else {
        return;
    };
    let l = lines(&h);
    // Birinchi qatorga "ab" dan keyin ham harflar sig'adi (so'z bo'linadi).
    assert!(l[0].starts_with("ab c"), "{l:?}");
    assert!(l.len() >= 2);
}

#[test]
fn balance_and_align_last() {
    let text = "Bir ikki uch tort besh olti yetti sakkiz to'qqiz o'n bir";
    let widths = |css: &str| -> Vec<f32> {
        let Some(h) = page(css, move || el("div").child(el("p").child(text))) else {
            return Vec::new();
        };
        h.backend.text_rects().iter().map(|(_, r)| r.w).collect()
    };
    let plain = widths("p { width: 300px }");
    let bal = widths("p { width: 300px; text-wrap: balance }");
    if plain.is_empty() {
        return;
    }
    assert_eq!(plain.len(), 2, "{plain:?}");
    assert_eq!(bal.len(), 2, "{bal:?}");
    let diff = |w: &[f32]| (w[0] - w[1]).abs();
    assert!(
        diff(&bal) < diff(&plain) / 2.0,
        "teng: {bal:?} vs {plain:?}"
    );

    let Some(h) = page("p { width: 300px; text-align-last: right }", move || {
        el("div").child(el("p").child(text))
    }) else {
        return;
    };
    let r = h.backend.text_rects();
    assert_eq!(r[0].1.x, 0.0, "birinchi qator chapda");
    assert!(
        (r[1].1.x + r[1].1.w - 300.0).abs() < 1.0,
        "oxirgi qator o'ngda: {r:?}"
    );
}

#[test]
fn tab_size() {
    let x_of = |css: &str| -> f32 {
        let Some(h) = page(css, || el("div").child(el("pre").child("\tX"))) else {
            return 0.0;
        };
        let r = h.backend.text_rects();
        r.iter()
            .find(|(t, _)| t.contains('X'))
            .map_or(0.0, |(t, r)| {
                r.x + r.w * (t.find('X').unwrap() as f32 / t.chars().count() as f32)
            })
    };
    let (a, b) = (x_of("pre { tab-size: 2 }"), x_of("pre { tab-size: 8 }"));
    assert!(b > a * 2.0, "{a} {b}");
}

#[test]
fn small_caps() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 200), || {
        el("div")
            .child(
                el("p")
                    .style("font-variant", "small-caps")
                    .style("font-size", "20px")
                    .child("Salom dunyo"),
            )
            .child(
                el("p")
                    .style("font-variant-caps", "all-small-caps")
                    .style("font-size", "20px")
                    .child("Ab"),
            )
    }) else {
        return;
    };
    h.settle();
    let rects = h.backend.text_rects();
    let texts: Vec<&str> = rects.iter().map(|(s, _)| s.trim()).collect();
    assert!(
        texts.contains(&"S") && texts.contains(&"ALOM DUNYO"),
        "{texts:?}"
    );
    assert!(texts.contains(&"AB"), "{texts:?}");
    let w = |t: &str| rects.iter().find(|(s, _)| s.trim() == t).unwrap().1.w;
    // "AB" kichraytirilgan: oddiy "S"dan bitta harf kengligi kichikroq.
    assert!(w("AB") / 2.0 < w("S"), "{} {}", w("AB"), w("S"));
}

#[test]
fn text_emphasis_marks() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 100), || {
        el("p")
            .attr("id", "p")
            .style("font-size", "28px")
            .style("margin", "30px 0 0")
            .style("text-emphasis", "filled dot rgb(255, 0, 0)")
            .child("Ab")
    }) else {
        return;
    };
    h.settle();
    let r = h.backend.text_rects()[0].1;
    let c = h.render();
    let k = c.w as f32 / 300.0;
    let reds: Vec<(usize, usize)> = (0..c.h)
        .flat_map(|y| (0..c.w).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let p = c.px[y * c.w + x];
            (p >> 16) & 255 > 200 && (p >> 8) & 255 < 80 && p & 255 < 80
        })
        .collect();
    assert!(!reds.is_empty());
    // Belgilar matn tepasida va ikki guruhda (har harf ustida).
    let top = (r.y + r.h * 0.3) * k;
    assert!(reds.iter().all(|&(_, y)| (y as f32) < top), "{r:?}");
    let mid = (r.x + r.w / 2.0) * k;
    assert!(reds.iter().any(|&(x, _)| (x as f32) < mid));
    assert!(reds.iter().any(|&(x, _)| (x as f32) > mid));
}

#[test]
fn initial_letter_drop_cap_spans_lines() {
    use nur::backend::Backend as _;
    let Some(h) = nur_native::Headless::new(
        &nur_native::Options::new("t").ephemeral().size(300, 300),
        || {
            nur::el("p").attr("id", "p").child(
                "Bir vaqtlar uzoq yurtda bir dono podshoh yashagan ekan va u har kuni bog'ida sayr qilar ekan.",
            )
        },
    ) else {
        return;
    };
    h.backend
        .add_stylesheet("p { margin: 0; width: 200px; line-height: 20px; font-size: 15px } p::first-letter { initial-letter: 3 }");
    h.settle();
    let rects = h.backend.text_rects();
    let cap = rects.iter().find(|r| r.0 == "B").expect("bosh harf");
    assert!(cap.1.h > 50.0, "3 qatorlik balandlik: {:?}", cap.1);
    // Keyingi uch qator harf o'ngidan boshlanadi.
    let next = rects
        .iter()
        .filter(|r| r.0 != "B" && r.1.y < 55.0)
        .map(|r| r.1.x)
        .fold(f32::MAX, f32::min);
    assert!(
        next > cap.1.x + cap.1.w - 1.0,
        "matn harfga yopishmadi: {next} {:?}",
        cap.1
    );
}

#[test]
fn text_box_trim_shrinks_block() {
    use nur::backend::Backend as _;
    let Some(h) = nur_native::Headless::new(
        &nur_native::Options::new("t").ephemeral().size(300, 200),
        || {
            nur::el("div")
                .child(nur::el("h1").attr("id", "a").child("Sarlavha"))
                .child(
                    nur::el("h1")
                        .attr("id", "b")
                        .attr("class", "t")
                        .child("Sarlavha"),
                )
        },
    ) else {
        return;
    };
    h.backend.add_stylesheet(
        "h1 { margin: 0; font-size: 30px; line-height: 50px } .t { text-box: trim-both cap alphabetic }",
    );
    h.settle();
    let r = |id| {
        h.backend
            .rect_of(h.backend.find_by_attr("id", id).unwrap())
            .unwrap()
    };
    let (a, b) = (r("a"), r("b"));
    assert!((a.h - 50.0).abs() < 0.5);
    // Faqat bosh harf balandligi (~0.7em) qoladi.
    assert!((b.h - 21.0).abs() < 2.0, "{b:?}");
    let t = h
        .backend
        .text_rects()
        .into_iter()
        .rfind(|t| t.1.y >= b.y - 20.0)
        .unwrap();
    assert!(t.1.y < b.y, "glif tepasi qutidan chiqadi: {t:?} {b:?}");
}

#[test]
fn shape_outside_circle_wraps_text_around() {
    use nur::backend::Backend as _;
    let Some(h) = nur_native::Headless::new(
        &nur_native::Options::new("t").ephemeral().size(400, 300),
        || {
            nur::el("div")
                .attr("id", "w")
                .child(nur::el("div").attr("class", "f"))
                .child("so'z ".repeat(150))
        },
    ) else {
        return;
    };
    h.backend.add_stylesheet(
        "#w { width: 300px; font-size: 10px; line-height: 10px } \
         .f { float: left; width: 100px; height: 100px; border-radius: 50%; shape-outside: circle(50%) }",
    );
    h.settle();
    let rects = h.backend.text_rects();
    let start = |y0: f32| {
        rects
            .iter()
            .filter(|r| r.1.y >= y0 && r.1.y < y0 + 9.0)
            .map(|r| r.1.x)
            .fold(f32::MAX, f32::min)
    };
    let (top, mid, below) = (start(0.0), start(45.0), start(110.0));
    assert!(mid >= 99.0, "o'rtada aylana to'liq eni: {mid}");
    assert!(top < mid - 15.0, "tepada aylana tor: {top} {mid}");
    assert!(below < 1.0, "floatdan keyin chapdan: {below}");
}

#[test]
fn hanging_punctuation_first() {
    use nur::backend::Backend as _;
    let Some(h) = nur_native::Headless::new(
        &nur_native::Options::new("t").ephemeral().size(300, 200),
        || {
            nur::el("div")
                .child(nur::el("p").attr("id", "a").child("«Salom» dedi u"))
                .child(nur::el("p").attr("id", "b").child("«Salom» dedi u"))
        },
    ) else {
        return;
    };
    h.backend
        .add_stylesheet("p { margin: 0 0 0 40px } #b { hanging-punctuation: first }");
    h.settle();
    let px = |id| {
        let r = h
            .backend
            .rect_of(h.backend.find_by_attr("id", id).unwrap())
            .unwrap();
        h.backend
            .text_rects()
            .into_iter()
            .filter(|t| t.1.y >= r.y && t.1.y < r.y + r.h - 1.0)
            .map(|t| t.1.x)
            .fold(f32::MAX, f32::min)
    };
    let (a, b) = (px("a"), px("b"));
    assert!((a - 40.0).abs() < 0.5, "{a}");
    assert!(b < 36.0, "« chetdan tashqarida: {b}");
}

#[test]
fn first_line_pseudo_styles_only_first_line() {
    use nur::backend::Backend as _;
    let Some(h) = nur_native::Headless::new(
        &nur_native::Options::new("t").ephemeral().size(300, 300),
        || {
            nur::el("p").attr("id", "p").child(
                "Birinchi qator katta harflar bilan yoziladi keyingilari esa oddiy bo'lib qoladi va davom etadi.",
            )
        },
    ) else {
        return;
    };
    h.backend.add_stylesheet(
        "p { margin: 0; width: 200px; font-size: 12px; line-height: 16px } p::first-line { font-size: 20px; color: rgb(255,0,0) }",
    );
    h.settle();
    let rects = h.backend.text_rects();
    let first_y = rects.iter().map(|r| r.1.y).fold(f32::MAX, f32::min);
    type Rows = Vec<(usize, f32)>;
    let (first, rest): (Rows, Rows) = (
        rects
            .iter()
            .filter(|r| r.1.y < first_y + 1.0)
            .map(|r| (r.0.trim().chars().count(), r.1.w))
            .collect(),
        rects
            .iter()
            .filter(|r| r.1.y >= first_y + 1.0)
            .map(|r| (r.0.trim().chars().count(), r.1.w))
            .collect(),
    );
    assert!(!first.is_empty() && !rest.is_empty());
    // Harf boshiga o'rtacha en: birinchi qatorda ~20/12 marta katta.
    let per = |v: &[(usize, f32)]| {
        v.iter().map(|r| r.1).sum::<f32>() / v.iter().map(|r| r.0).sum::<usize>() as f32
    };
    let (a, b) = (per(&first), per(&rest));
    assert!(a > b * 1.4, "{a} / {b}");
    let t = h.backend.painted_text();
    assert_eq!(t.matches("Birinchi").count(), 1, "{t}");
    assert!(t.contains("davom"), "{t}");
}

#[test]
fn text_wrap_pretty_avoids_orphan() {
    use nur::backend::Backend as _;
    let text = "Bugun ertalab bozorga borib olma nok uzum va qovun sotib oldik";
    let Some(h) = nur_native::Headless::new(
        &nur_native::Options::new("t").ephemeral().size(500, 400),
        move || {
            nur::el("div")
                .child(nur::el("p").attr("id", "a").child(text))
                .child(nur::el("p").attr("id", "b").child(text))
        },
    ) else {
        return;
    };
    h.backend
        .add_stylesheet("p { margin: 0 0 20px; font-size: 14px } #b { text-wrap: pretty }");
    // Oxirgi qatordagi so'zlar soni va qatorlar soni.
    let last = |id: &str| {
        let r = h
            .backend
            .rect_of(h.backend.find_by_attr("id", id).unwrap())
            .unwrap();
        let mine: Vec<_> = h
            .backend
            .text_rects()
            .into_iter()
            .filter(|t| t.1.y >= r.y && t.1.y < r.y + r.h)
            .collect();
        let y = mine.iter().map(|t| t.1.y).fold(f32::MIN, f32::max);
        let ys: std::collections::BTreeSet<i32> = mine.iter().map(|t| t.1.y as i32).collect();
        let words: usize = mine
            .iter()
            .filter(|t| t.1.y >= y - 0.5)
            .map(|t| t.0.split_whitespace().count())
            .sum();
        (words, ys.len())
    };
    let mut checked = 0;
    for w in (120..400).step_by(7) {
        h.backend.add_stylesheet(&format!("p {{ width: {w}px }}"));
        h.settle();
        h.render();
        let (wa, na) = last("a");
        if wa == 1 && na >= 2 {
            let (wb, nb) = last("b");
            assert!(wb >= 2, "en {w}: pretty oxirida {wb} so'z");
            assert_eq!(na, nb, "qatorlar soni o'zgarmaydi");
            checked += 1;
        }
    }
    assert!(checked > 0, "yolg'iz so'zli holat topilmadi");
}

#[test]
fn box_decoration_break_clone() {
    use nur::backend::Backend as _;
    let run = |clone: bool| {
        let h = nur_native::Headless::new(
            &nur_native::Options::new("t").ephemeral().size(300, 200),
            move || {
                nur::el("p").child(
                    nur::el("span")
                        .attr("class", if clone { "c" } else { "s" })
                        .child("Bir ikki uch tort besh olti yetti sakkiz toqqiz on"),
                )
            },
        )?;
        h.backend.add_stylesheet(
            "p { margin: 0; width: 150px; line-height: 30px } span { background: rgb(255,0,0); padding: 0 10px } .c { box-decoration-break: clone }",
        );
        h.settle();
        let c = h.render();
        let rects = h.backend.text_rects();
        let y1 = rects.iter().map(|r| r.1.y).fold(f32::MAX, f32::min);
        let x2 = rects
            .iter()
            .filter(|r| r.1.y > y1 + 5.0)
            .map(|r| r.1.x)
            .fold(f32::MAX, f32::min);
        let k = c.w as f32 / 300.0;
        let red = c.px[(45.0 * k) as usize * c.w + (2.0 * k) as usize] & 0xffffff == 0xff0000;
        Some((x2, red))
    };
    let (Some((xs, _)), Some((xc, red))) = (run(false), run(true)) else {
        return;
    };
    assert!(xs < 1.0, "slice: ikkinchi qator chetdan: {xs}");
    assert!((xc - 10.0).abs() < 1.0, "clone: padding qayta: {xc}");
    assert!(red, "clone: fon qator boshida ham");
}

#[test]
fn tabular_nums_and_font_kerning() {
    use nur::backend::Backend as _;
    let Some(h) = nur_native::Headless::new(
        &nur_native::Options::new("t").ephemeral().size(400, 300),
        || {
            nur::el("div")
                .child(nur::el("p").attr("class", "t").child("1111111111"))
                .child(nur::el("p").attr("class", "t").child("0000000000"))
                .child(nur::el("p").child("1111111111"))
                .child(nur::el("p").child("AVAVAVAV"))
                .child(nur::el("p").attr("class", "k").child("AVAVAVAV"))
        },
    ) else {
        return;
    };
    h.backend.add_stylesheet(
        "p { margin: 0 } .t { font-variant-numeric: tabular-nums } .k { font-kerning: none }",
    );
    h.settle();
    let w: Vec<f32> = h.backend.text_rects().iter().map(|r| r.1.w).collect();
    assert!((w[0] - w[1]).abs() < 0.5, "tabular: {w:?}");
    assert!(w[2] < w[0] - 3.0, "proporsional 1 tor: {w:?}");
    assert!(w[4] > w[3] + 1.0, "kerningsiz kengroq: {w:?}");
}

#[test]
fn ruby_annotation_above_base() {
    use nur::backend::Backend as _;
    let Some(h) = nur_native::Headless::new(
        &nur_native::Options::new("t").ephemeral().size(400, 200),
        || {
            nur::el("p")
                .child("Shahar ")
                .child(
                    nur::el("ruby")
                        .child("Toshkent")
                        .child(nur::el("rp").child("("))
                        .child(nur::el("rt").child("poytaxt"))
                        .child(nur::el("rp").child(")")),
                )
                .child(" katta")
        },
    ) else {
        return;
    };
    h.backend
        .add_stylesheet("p { margin: 20px 0; font-size: 20px }");
    h.settle();
    let r = h.backend.text_rects();
    let get = |t: &str| {
        r.iter()
            .find(|x| x.0.trim() == t)
            .unwrap_or_else(|| panic!("{t}: {r:?}"))
            .1
    };
    let (rt, base, before) = (get("poytaxt"), get("Toshkent"), get("Shahar"));
    assert!(rt.y + rt.h <= base.y + 1.0, "izoh ustida: {rt:?} {base:?}");
    assert!(rt.h < base.h, "izoh kichik");
    assert!(
        (base.y + base.h - before.y - before.h).abs() < 1.0,
        "asos qator bilan bir chiziqda: {base:?} {before:?}"
    );
    assert!(!h.backend.painted_text().contains('('), "rp ko'rinmaydi");
}
