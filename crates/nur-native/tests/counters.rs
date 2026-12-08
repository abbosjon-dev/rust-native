//! CSS hisoblagichlari: `counter-reset`, `counter-increment`, `counter-set`,
//! `counter()` va `counters()`.

use nur::backend::Backend as _;
use nur::el;
use nur_native::{Headless, Options};

fn page(css: &str, view: impl Fn() -> nur::El + 'static) -> Option<Headless> {
    let h = Headless::new(&Options::new("t").ephemeral().size(400, 400), view)?;
    h.backend.add_stylesheet(css);
    h.settle();
    Some(h)
}

fn texts(h: &Headless) -> String {
    h.backend.painted_text()
}

#[test]
fn headings_numbered() {
    let css = "body { counter-reset: h; }
        h2 { counter-increment: h; counter-reset: s; }
        h2::before { content: counter(h) \". \"; }
        h3 { counter-increment: s; }
        h3::before { content: counter(h) \".\" counter(s, lower-alpha) \" \"; }";
    let Some(h) = page(css, || {
        el("div")
            .child(el("h2").child("Kirish"))
            .child(el("h3").child("Maqsad"))
            .child(el("h3").child("Reja"))
            .child(el("h2").child("Xulosa"))
            .child(el("h3").child("Yakun"))
    }) else {
        return;
    };
    let t = texts(&h);
    for want in [
        "1. Kirish",
        "1.a Maqsad",
        "1.b Reja",
        "2. Xulosa",
        "2.a Yakun",
    ] {
        assert!(t.contains(want), "{want:?} yo'q: {t}");
    }
}

#[test]
fn nested_counters() {
    let css = "ol { counter-reset: item; list-style: none; }
        li { counter-increment: item; }
        li::before { content: counters(item, \".\") \") \"; }
        .x { counter-set: item 7; }";
    let Some(h) = page(css, || {
        el("ol")
            .child(el("li").child("bir"))
            .child(
                el("li").child("ikki").child(
                    el("ol")
                        .child(el("li").child("ichki"))
                        .child(el("li").child("yana")),
                ),
            )
            .child(el("li").attr("class", "x").child("sakkiz"))
    }) else {
        return;
    };
    let t = texts(&h);
    for want in ["1) bir", "2) ikki", "2.1) ichki", "2.2) yana", "8) sakkiz"] {
        assert!(t.contains(want), "{want:?} yo'q: {t}");
    }
}
