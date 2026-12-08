//! `mix-blend-mode`: multiply, screen, difference.

use nur::backend::Backend as _;
use nur::el;
use nur_native::{Headless, Options};

fn mixed(mode: &str, extra: &str) -> Option<(u32, u32, u32)> {
    let h = Headless::new(&Options::new("t").ephemeral().size(200, 200), || {
        el("div").attr("id", "bg").child(el("div").attr("id", "fg"))
    })?;
    h.backend.add_stylesheet(&format!(
        "body {{ margin: 0 }} #bg {{ width: 100px; height: 100px; background: rgb(200, 100, 50); padding: 20px }}
         #fg {{ width: 50px; height: 50px; background: rgb(100, 200, 255); mix-blend-mode: {mode}; {extra} }}"
    ));
    h.settle();
    let c = h.render();
    let k = c.w / 200;
    let p = c.px[(40 * k) * c.w + 40 * k];
    Some(((p >> 16) & 255, (p >> 8) & 255, p & 255))
}

#[test]
fn blend_modes() {
    let Some(m) = mixed("multiply", "") else {
        return;
    };
    // 200·100/255 ≈ 78, 100·200/255 ≈ 78, 50·255/255 = 50.
    assert_eq!(m, (78, 78, 50), "multiply");
    let s = mixed("screen", "").unwrap();
    // b + s - b·s: 200+100-78 = 222, 100+200-78 = 222, 255.
    assert_eq!(s, (222, 222, 255), "screen");
    let d = mixed("difference", "").unwrap();
    assert_eq!(d, (100, 100, 205), "difference");
    // Joylashgan element ham (o'z qatlamida).
    let p = mixed("multiply", "position: relative; left: 0").unwrap();
    assert_eq!(p, (78, 78, 50), "positioned");
    let n = mixed("normal", "").unwrap();
    assert_eq!(n, (100, 200, 255));
}
