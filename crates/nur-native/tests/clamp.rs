//! `clamp()`, `min()`, `max()` foizlar bilan — ota o'lchami ma'lum bo'lganda hisoblanadi.

use nur::el;
use nur_native::{Headless, Options};

fn width(parent: f32, w: &str) -> Option<f32> {
    let pw = format!("{parent}px");
    let w = w.to_owned();
    let h = Headless::new(&Options::new("t").ephemeral().size(1000, 200), move || {
        el("div").style("width", pw.as_str()).child(
            el("div")
                .attr("id", "x")
                .style("width", w.as_str())
                .style("height", "10px"),
        )
    })?;
    h.settle();
    let b = &h.backend;
    Some(b.rect_of(b.find_by_attr("id", "x")?)?.w)
}

#[test]
fn clamp_min_max() {
    let Some(w) = width(150.0, "clamp(100px, 50%, 300px)") else {
        return;
    };
    assert_eq!(w, 100.0, "pastki chegara");
    assert_eq!(width(400.0, "clamp(100px, 50%, 300px)"), Some(200.0));
    assert_eq!(
        width(800.0, "clamp(100px, 50%, 300px)"),
        Some(300.0),
        "yuqori chegara"
    );
    assert_eq!(width(200.0, "min(100%, 250px)"), Some(200.0));
    assert_eq!(width(600.0, "min(100%, 250px)"), Some(250.0));
    assert_eq!(width(600.0, "max(50%, 100px, 120px)"), Some(300.0));
    assert_eq!(width(100.0, "max(50%, 100px, 120px)"), Some(120.0));
    assert_eq!(
        width(500.0, "clamp(10px, 30px, 20px)"),
        Some(20.0),
        "px clamp"
    );
}
