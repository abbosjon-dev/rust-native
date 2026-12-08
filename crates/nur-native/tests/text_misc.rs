//! `<sup>`/`<sub>`, `vertical-align`, `text-indent`, `word-spacing`.

use nur::el;
use nur_native::{Headless, Options};

fn ink_rows(c: &nur_native::raster::Canvas, x0: usize, x1: usize) -> (usize, usize) {
    let dark = |p: u32| ((p >> 16) & 255) < 128;
    let rows: Vec<usize> = (0..c.h)
        .filter(|&y| (x0..x1.min(c.w)).any(|x| dark(c.px[y * c.w + x])))
        .collect();
    (*rows.first().unwrap_or(&0), *rows.last().unwrap_or(&0))
}

#[test]
fn sup_sub_shift_baseline() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 80), || {
        el("p")
            .style("background", "white")
            .style("color", "black")
            .style("font-size", "20px")
            .style("margin", "0")
            .child(
                el("span")
                    .attr("id", "a")
                    .style("display", "inline-block")
                    .child("x"),
            )
            .child(el("sup").child("2"))
            .child(el("span").child(" + "))
            .child(
                el("span")
                    .attr("id", "b")
                    .style("display", "inline-block")
                    .child("y"),
            )
            .child(el("sub").child("i"))
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    let (a, bb) = (r("a"), r("b"));
    let c = h.render();
    // "2" — `x` dan o'ngda, yuqoriroqda; "i" — `y` dan o'ngda, pastroqda.
    let k = (c.w as f32 / 300.0) as usize;
    let x_ink = ink_rows(&c, (a.x as usize) * k, ((a.x + a.w) as usize) * k);
    let sup_ink = ink_rows(
        &c,
        ((a.x + a.w) as usize) * k,
        ((a.x + a.w) as usize + 10) * k,
    );
    assert!(
        sup_ink.0 + 4 * k < x_ink.0,
        "sup yuqorida: {sup_ink:?} vs {x_ink:?}"
    );
    let y_ink = ink_rows(&c, (bb.x as usize) * k, ((bb.x + bb.w) as usize) * k);
    let sub_ink = ink_rows(
        &c,
        ((bb.x + bb.w) as usize) * k,
        ((bb.x + bb.w) as usize + 7) * k,
    );
    assert!(
        sub_ink.1 > y_ink.1 - k,
        "sub pastda: {sub_ink:?} vs {y_ink:?}"
    );
    assert!(sub_ink.0 > x_ink.0, "sub boshi pastroq: {sub_ink:?}");
    // Qator balandligi sup/sub uchun kengayadi.
    let p = b.rect_of(b.find_by_attr("id", "a").unwrap()).unwrap();
    assert!(p.y > 0.5, "sup uchun joy: {}", p.y);
}

#[test]
fn indent_and_word_spacing() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 120), || {
        el("div")
            .child(
                el("p")
                    .style("text-indent", "40px")
                    .style("margin", "0")
                    .child(
                        el("span")
                            .attr("id", "first")
                            .style("display", "inline-block")
                            .child("Bir"),
                    )
                    .child(" ikki uch"),
            )
            .child(
                el("p")
                    .style("word-spacing", "30px")
                    .style("margin", "0")
                    .child(
                        el("span")
                            .attr("id", "w1")
                            .style("display", "inline-block")
                            .child("a"),
                    )
                    .child(" z ")
                    .child(
                        el("span")
                            .attr("id", "w2")
                            .style("display", "inline-block")
                            .child("b"),
                    ),
            )
            .child(
                el("p")
                    .style("margin", "0")
                    .child(
                        el("span")
                            .attr("id", "n1")
                            .style("display", "inline-block")
                            .child("a"),
                    )
                    .child(" z ")
                    .child(
                        el("span")
                            .attr("id", "n2")
                            .style("display", "inline-block")
                            .child("b"),
                    ),
            )
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    assert_eq!(r("first").x, 40.0);
    let gap = r("w2").x - (r("w1").x + r("w1").w);
    let normal = r("n2").x - (r("n1").x + r("n1").w);
    assert!((gap - normal - 60.0).abs() < 0.5, "{gap} vs {normal}");
}

#[test]
fn space_between_inline_blocks() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 60), || {
        el("p")
            .child(
                el("span")
                    .attr("id", "a")
                    .style("display", "inline-block")
                    .child("a"),
            )
            .child(" ")
            .child(
                el("span")
                    .attr("id", "b")
                    .style("display", "inline-block")
                    .child("b"),
            )
            .child(
                el("span")
                    .attr("id", "c")
                    .style("display", "inline-block")
                    .child("c"),
            )
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    let gap = r("b").x - (r("a").x + r("a").w);
    assert!((3.0..6.0).contains(&gap), "bo'shliq kengligi: {gap}");
    assert!(
        (r("c").x - (r("b").x + r("b").w)).abs() < 0.01,
        "bo'shliqsiz — yopishgan"
    );
}

#[test]
fn text_align_justify() {
    let words = |p: nur::El| {
        (0..12).fold(p, |p, i| {
            p.child(
                el("span")
                    .attr("id", format!("w{i}"))
                    .style("display", "inline-block")
                    .child("so'z"),
            )
            .child(" ")
        })
    };
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 200), move || {
        words(
            el("p")
                .style("width", "200px")
                .style("text-align", "justify")
                .style("margin", "0"),
        )
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    let r = |i: usize| {
        b.rect_of(b.find_by_attr("id", &format!("w{i}")).unwrap())
            .unwrap()
    };
    let first_y = r(0).y;
    let last_on_first = (0..12).take_while(|i| r(*i).y == first_y).last().unwrap();
    assert!(last_on_first < 11, "bir necha qator bo'lishi kerak");
    let right = r(last_on_first).x + r(last_on_first).w;
    assert!(
        (right - 200.0).abs() < 0.6,
        "birinchi qator o'ng chetgacha: {right}"
    );
    assert_eq!(r(0).x, 0.0);
    // Oxirgi qator — chapga (kengaymaydi).
    let last = r(11);
    let prev = r(10);
    if prev.y == last.y {
        let gap = last.x - (prev.x + prev.w);
        assert!(gap < 6.0, "oxirgi qator oddiy bo'shliq: {gap}");
    }
}

#[test]
fn text_transform_cases() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 120), || {
        el("div")
            .child(
                el("p")
                    .style("text-transform", "uppercase")
                    .child("katta harf"),
            )
            .child(
                el("p")
                    .style("text-transform", "lowercase")
                    .child("KICHIK Harf"),
            )
            .child(
                el("p")
                    .style("text-transform", "capitalize")
                    .child("har bir so'z boshi"),
            )
    }) else {
        return;
    };
    h.settle();
    let t = h.backend.painted_text();
    assert!(t.contains("KATTA HARF"), "{t}");
    assert!(t.contains("kichik harf"), "{t}");
    assert!(t.contains("Har Bir So'z Boshi"), "{t}");
}
