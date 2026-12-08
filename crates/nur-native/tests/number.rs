//! `<input type=number>`: ↑/↓ qadami, chegaralar, faqat son belgilari.

use nur::{Signal, el, signal};
use nur_native::{Headless, Options};

fn start(step: &str, min: &str, max: &str) -> Option<(Headless, Signal<String>)> {
    let value = signal(String::new());
    let (step, min, max) = (step.to_owned(), min.to_owned(), max.to_owned());
    let h = Headless::new(
        &Options::new("t").ephemeral().size(320, 120).scale(1.0),
        move || {
            el("div").style("padding", "16px").child(
                el("input")
                    .attr("type", "number")
                    .attr("step", step.as_str())
                    .attr("min", min.as_str())
                    .attr("max", max.as_str())
                    .attr("autofocus", "")
                    .on_input(move |v| value.set(v)),
            )
        },
    )?;
    h.settle();
    let input = h.backend.find_by_tag("input").expect("maydon");
    let r = h.backend.rect_of(input).expect("ko'rinadi");
    h.click_at(r.x + 10.0, r.y + r.h / 2.0);
    Some((h, value))
}

#[test]
fn arrows_step_within_bounds() {
    let Some((h, value)) = start("5", "0", "20") else {
        return;
    };
    let b = &h.backend;
    b.key("ArrowUp", None, false, false);
    assert_eq!(value.get(), "5", "bo'shdan: min, keyin qadam");
    b.key("ArrowUp", None, false, false);
    b.key("ArrowUp", None, false, false);
    b.key("ArrowUp", None, false, false);
    b.key("ArrowUp", None, false, false);
    assert_eq!(value.get(), "20", "max'dan oshmaydi");
    b.key("ArrowDown", None, false, false);
    assert_eq!(value.get(), "15");
    // Qo'lda yozilgan 7 → ↑ qadam to'ridagi 10 ga.
    b.key("a", None, false, true);
    b.type_text("7x");
    assert_eq!(value.get(), "7", "harf yozilmaydi");
    b.key("ArrowUp", None, false, false);
    assert_eq!(value.get(), "10");
    // Ctrl+Z qadamni qaytaradi.
    b.key("z", None, false, true);
    assert_eq!(value.get(), "7");
}

#[test]
fn fractional_step() {
    let Some((h, value)) = start("0.1", "", "") else {
        return;
    };
    let b = &h.backend;
    b.type_text("1.25");
    b.key("ArrowDown", None, false, false);
    assert_eq!(value.get(), "1.2");
    b.key("ArrowDown", None, false, false);
    assert_eq!(value.get(), "1.1");
    b.key("ArrowUp", None, false, false);
    assert_eq!(value.get(), "1.2", "1.1/0.1 xatosi qadamni yutmaydi");
}
