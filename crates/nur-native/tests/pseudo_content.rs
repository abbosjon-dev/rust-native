//! `::before`/`::after` `content`: escape'lar, `attr()`, bir nechta satr, qo'shtirnoqlar.

use nur::backend::Backend as _;
use nur::el;
use nur_native::{Headless, Options};

#[test]
fn content_values() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 120), || {
        el("div")
            .child(el("p").attr("class", "a").child("bir"))
            .child(el("p").attr("class", "b").attr("data-n", "7").child("ikki"))
            .child(el("q").child("iqtibos"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        r#".a::before { content: "\2022  " }
           .b::after { content: " (" attr(data-n) " ta)" }
           q::before { content: open-quote } q::after { content: close-quote }"#,
    );
    h.settle();
    let t = h.backend.painted_text();
    assert!(t.contains("• bir"), "{t}");
    assert!(t.contains("ikki (7 ta)"), "{t}");
    assert!(t.contains("“iqtibos”"), "{t}");
}
