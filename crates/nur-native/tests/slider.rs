//! `Slider` (input type=range): sichqoncha bilan sudrash, klaviatura, chizish.

use nur::widgets::Slider;
use nur::{Signal, el, signal};
use nur_native::{Headless, Options};

fn app(value: Signal<i32>) -> impl FnOnce() -> nur::El {
    move || {
        el("div").style("padding", "24px").child(
            Slider::new(value)
                .range(0, 50)
                .step(5)
                .label("Davomiyligi")
                .value_text(|m| format!("{m} daqiqa")),
        )
    }
}

fn start() -> Option<(Headless, Signal<i32>)> {
    let value = signal(10);
    let h = Headless::new(
        &Options::new("t").ephemeral().size(320, 140).scale(2.0),
        app(value),
    )?;
    h.settle();
    Some((h, value))
}

#[test]
fn drag_and_keys_change_value() {
    let Some((h, value)) = start() else { return };
    let input = h.backend.find_by_tag("input").expect("slayder");
    let r = h.backend.rect_of(input).expect("ko'rinadi");
    let y = r.y + r.h / 2.0;
    // Eng o'ngga bosish — maksimum.
    h.backend.pointer_down(r.x + r.w - 1.0, y);
    assert_eq!(value.get(), 50);
    // Sudrash: o'rtaga — 25 (qadam 5).
    h.backend.pointer_move(r.x + r.w / 2.0, y);
    assert_eq!(value.get(), 25);
    h.backend.pointer_up(r.x + r.w / 2.0, y);
    assert!(h.backend.find_text("25 daqiqa").is_some());
    if let Ok(dir) = std::env::var("NUR_SHOTS") {
        h.settle();
        h.save_png(&format!("{dir}/slider.png")).unwrap();
    }
    // Klaviatura: fokus slayderda.
    assert_eq!(h.backend.focused(), Some(input));
    h.backend.key("ArrowRight", None, false, false);
    assert_eq!(value.get(), 30);
    h.backend.key("Home", None, false, false);
    assert_eq!(value.get(), 0);
    h.backend.key("ArrowLeft", None, false, false);
    assert_eq!(value.get(), 0, "chegaradan chiqmaydi");
    h.backend.key("End", None, false, false);
    assert_eq!(value.get(), 50);
}
