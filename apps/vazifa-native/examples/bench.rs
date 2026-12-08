//! Kadr vaqtini o'lchash: `cargo run --release -p vazifa-native --example bench`.

use nur_native::{Headless, Options};
use std::time::Instant;

fn main() {
    let scale: f32 = std::env::var("SCALE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2.0);
    let h = Headless::new(
        &Options::new("Vazifa")
            .scale(scale)
            .ephemeral()
            .size(420, 760),
        vazifa::app,
    )
    .expect("shrift");
    h.settle();
    for t in [
        "Non olish",
        "Kitob o'qish 📚",
        "Sport 🏃",
        "Arabcha: السلام",
        "学习中文",
    ] {
        h.backend.type_text(t);
        h.backend.key("Enter", None, false, false);
        h.advance(0);
    }
    h.settle();
    let n = std::env::var("N")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(60);
    let t0 = Instant::now();
    for i in 0..n {
        // Sichqoncha qatorlar ustida yuradi: hover o'zgaradi, har kadr qayta chiziladi.
        h.backend
            .pointer_move(200.0, 200.0 + (i % 10) as f32 * 30.0);
        h.render();
    }
    let dt = t0.elapsed().as_secs_f64() * 1000.0 / n as f64;
    println!("scale {scale}: {dt:.2} ms/kadr");
}
