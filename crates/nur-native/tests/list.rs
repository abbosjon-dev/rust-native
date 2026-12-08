//! `<ul>/<ol>` markerlari: disc, ichma-ich — circle, raqamlar (`start`), `list-style: none`.

use nur::el;
use nur_native::{Headless, Options};

#[test]
fn markers_are_painted() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 300), || {
        el("div")
            .child(
                el("ul").child(el("li").attr("id", "a").child("Non")).child(
                    el("li")
                        .child("Sut")
                        .child(el("ul").child(el("li").child("ichki"))),
                ),
            )
            .child(
                el("ol")
                    .attr("start", "9")
                    .child(el("li").attr("id", "n").child("bir"))
                    .child(el("li").child("ikki")),
            )
            .child(
                el("ul")
                    .style("list-style", "none")
                    .child(el("li").attr("id", "z").child("yo'q")),
            )
    }) else {
        return;
    };
    h.settle();
    let c = h.render();
    let b = &h.backend;
    // `li` chap chetidan chapdagi 30px ichida qora piksellar soni.
    let ink = |id: &str| {
        let r = b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
        let (x1, y0) = (r.x as usize, r.y as usize);
        (y0..y0 + r.h as usize)
            .flat_map(|y| (x1.saturating_sub(30)..x1).map(move |x| (x, y)))
            .filter(|&(x, y)| c.px[y * c.w + x] & 0xff < 120)
            .count()
    };
    assert!(ink("a") > 4, "disc");
    assert!(ink("n") > ink("a"), "raqam (9.) — kattaroq");
    assert_eq!(ink("z"), 0, "list-style: none");
}

#[test]
fn marker_kinds_shot() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(360, 140), || {
        let ol = |attrs: &[(&str, &str)]| {
            let mut e = el("ol");
            for (k, v) in attrs {
                e = e.attr(k, *v);
            }
            e.child(el("li").child("bir"))
                .child(el("li").child("ikki"))
                .child(el("li").child("uch"))
        };
        el("div")
            .style("display", "flex")
            .style("background", "white")
            .child(ol(&[("type", "a")]))
            .child(ol(&[("type", "I"), ("start", "4")]))
            .child(ol(&[("reversed", "")]))
    }) else {
        return;
    };
    h.settle();
    if let Ok(dir) = std::env::var("NUR_SHOTS") {
        h.save_png(&format!("{dir}/markers.png")).unwrap();
    }
}
