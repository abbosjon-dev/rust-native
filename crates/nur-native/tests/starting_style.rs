//! `@starting-style`: element paydo bo'lganda o'tish boshlang'ich uslubdan boshlanadi.

use nur::backend::Backend as _;
use nur::el;
use nur_native::{Headless, Options};

#[test]
fn entry_transition() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 200), || {
        el("div")
            .child(el("div").attr("id", "x"))
            .child(el("div").attr("id", "y"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "#x, #y { height: 10px; width: 200px; transition: width 1s linear }
         @starting-style { #x { width: 0px } }",
    );
    let b = &h.backend;
    let w = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap().w;
    h.render();
    assert!(w("x") < 20.0, "boshida {}", w("x"));
    assert_eq!(w("y"), 200.0, "@starting-style yo'q — darhol");
    h.advance(500);
    h.render();
    assert!((w("x") - 100.0).abs() < 20.0, "o'rtada {}", w("x"));
    h.settle();
    assert_eq!(w("x"), 200.0);
}

#[test]
fn animation_iterations_direction_fill() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 200), || {
        el("div")
            .child(el("div").attr("id", "alt"))
            .child(el("div").attr("id", "fwd"))
            .child(el("div").attr("id", "none"))
            .child(el("div").attr("id", "rev"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "@keyframes grow { from { width: 0px } to { width: 100px } }
         div div { height: 5px; width: 10px }
         #alt { animation: grow 1s linear infinite alternate }
         #fwd { animation: grow 1s linear forwards }
         #none { animation: grow 1s linear }
         #rev { animation-name: grow; animation-duration: 1s; animation-timing-function: linear;
                animation-direction: reverse; animation-iteration-count: 2 }",
    );
    let b = &h.backend;
    let w = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap().w;
    let near = |a: f32, b: f32| (a - b).abs() < 3.0;
    h.render();
    h.advance(250);
    h.render();
    assert!(
        near(w("alt"), 25.0) && near(w("rev"), 75.0),
        "{} {}",
        w("alt"),
        w("rev")
    );
    h.advance(1000);
    h.render();
    // 1.25 s: alternate — orqaga (75), reverse 2-takror — yana 75.
    assert!(
        near(w("alt"), 75.0) && near(w("rev"), 75.0),
        "{} {}",
        w("alt"),
        w("rev")
    );
    h.advance(1000);
    h.render();
    // 2.25 s: tugaganlar — forwards oxirida, qolganlari asl enida.
    assert_eq!((w("fwd"), w("none"), w("rev")), (100.0, 10.0, 10.0));
    assert!(near(w("alt"), 25.0), "{}", w("alt"));
}

#[test]
fn more_animatable_properties() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 300), || {
        el("div")
            .style("position", "relative")
            .child(el("div").attr("id", "slide"))
            .child(el("div").attr("id", "pad"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "@keyframes slide { from { left: 0px; margin-top: 0px } to { left: 200px; margin-top: 40px } }
         @keyframes pad { from { padding-left: 0px; max-height: 0px } to { padding-left: 100px; max-height: 100px } }
         #slide { position: absolute; width: 10px; height: 10px; animation: slide 1s linear }
         #pad { height: 300px; width: 300px; box-sizing: content-box; animation: pad 1s linear }",
    );
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    h.render();
    h.advance(500);
    h.render();
    let (s, p) = (r("slide"), r("pad"));
    assert!(
        (s.x - 100.0).abs() < 3.0 && (s.y - 20.0).abs() < 3.0,
        "{s:?}"
    );
    // padding-left 50 (content-box: eni 350), max-height 50.
    assert!(
        (p.w - 350.0).abs() < 3.0 && (p.h - 50.0).abs() < 3.0,
        "{p:?}"
    );
}

#[test]
fn multiple_animations() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 300), || {
        el("div").child(el("div").attr("id", "m"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "@keyframes w { from { width: 0px } to { width: 100px } }
         @keyframes hh { from { height: 0px } to { height: 200px } }
         #m { width: 10px; height: 10px; animation: w 1s linear, hh 2s linear }",
    );
    let b = &h.backend;
    let r = || b.rect_of(b.find_by_attr("id", "m").unwrap()).unwrap();
    h.render();
    h.advance(500);
    h.render();
    let m = r();
    assert!(
        (m.w - 50.0).abs() < 3.0 && (m.h - 50.0).abs() < 3.0,
        "{m:?}"
    );
    h.advance(1000);
    h.render();
    let m = r();
    assert!(
        (m.w - 10.0).abs() < 0.5 && (m.h - 150.0).abs() < 3.0,
        "{m:?}"
    );
}

#[test]
fn scroll_timeline() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 200), || {
        el("div")
            .child(el("div").attr("id", "bar"))
            .child(el("div").style("height", "600px"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "@keyframes grow { from { width: 0px } to { width: 400px } }
         #bar { position: fixed; top: 0; left: 0; height: 4px; width: 0px;
                animation: grow linear; animation-timeline: scroll(root) }",
    );
    let b = &h.backend;
    let w = || b.rect_of(b.find_by_attr("id", "bar").unwrap()).unwrap().w;
    h.settle();
    assert!(w() < 2.0, "{}", w());
    // Hujjat 600 px, oyna 200 px: 200 px siljish — yarmi.
    b.wheel(100.0, 100.0, 200.0);
    h.settle();
    h.render();
    assert!((w() - 200.0).abs() < 8.0, "{}", w());
}

#[test]
fn interpolate_size_height_auto() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 300), || {
        el("div")
            .child(
                el("div")
                    .attr("id", "acc")
                    .child(el("div").style("height", "100px")),
            )
            .child(el("div").attr("id", "after").style("height", "5px"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        ":root { interpolate-size: allow-keywords }
         #acc { height: 0px; overflow: hidden; transition: height 1s linear }",
    );
    let b = &h.backend;
    let y = || b.rect_of(b.find_by_attr("id", "after").unwrap()).unwrap().y;
    h.settle();
    let y0 = y();
    b.add_stylesheet("#acc { height: auto }");
    h.render();
    h.advance(500);
    h.render();
    let mid = y() - y0;
    assert!((mid - 50.0).abs() < 15.0, "o'rtada ~50: {mid}");
    h.settle();
    assert!((y() - y0 - 100.0).abs() < 0.5, "oxirida auto: {}", y() - y0);
    // Orqaga: auto → 0.
    b.add_stylesheet("#acc { height: 0px }");
    h.render();
    h.advance(500);
    h.render();
    let mid = y() - y0;
    assert!((mid - 50.0).abs() < 15.0, "qaytishda o'rtada: {mid}");
}

#[test]
fn view_timeline_animation_range() {
    let make = |range: &'static str| {
        let h = Headless::new(&Options::new("t").ephemeral().size(400, 200), || {
            el("div")
                .child(el("div").style("height", "300px"))
                .child(el("div").attr("id", "c"))
                .child(el("div").style("height", "600px"))
        })?;
        h.backend.add_stylesheet(&format!(
            "@keyframes grow {{ from {{ width: 0px }} to {{ width: 400px }} }}
             #c {{ height: 100px; width: 0px; animation: grow linear;
                   animation-timeline: view(); animation-range: {range} }}"
        ));
        h.backend.set_smooth_scroll(false);
        h.settle();
        h.backend.wheel(100.0, 100.0, 150.0);
        h.settle();
        h.render();
        h.render();
        let b = &h.backend;
        Some(b.rect_of(b.find_by_attr("id", "c").unwrap()).unwrap().w)
    };
    let Some(entry) = make("entry") else {
        return;
    };
    // Oyna 200, karta 100: 150 siljishda karta 50 px kirgan — entry yarmi.
    assert!((entry - 200.0).abs() < 10.0, "entry: {entry}");
    let cover = make("normal").unwrap();
    assert!(
        (cover - 400.0 * 50.0 / 300.0).abs() < 10.0,
        "cover: {cover}"
    );
    let custom = make("entry 0% entry 50%").unwrap();
    assert!(
        (custom - 400.0).abs() < 10.0,
        "entry 50% da tugaydi: {custom}"
    );
}

#[test]
fn exit_transition_with_allow_discrete() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 200), || {
        el("div")
            .child(el("div").attr("id", "m").child("Xabar"))
            .child(el("div").attr("id", "n").child("Oddiy"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "#m { transition: opacity 1s linear, display 1s allow-discrete }
         #n { transition: opacity 1s linear }",
    );
    let b = &h.backend;
    h.settle();
    b.add_stylesheet("#m, #n { display: none; opacity: 0 }");
    h.render();
    h.advance(500);
    h.render();
    let t = b.painted_text();
    assert!(
        t.contains("Xabar"),
        "chiqish o'tishi davomida ko'rinadi: {t}"
    );
    assert!(
        !t.contains("Oddiy"),
        "allow-discrete'siz darhol yashirinadi: {t}"
    );
    h.settle();
    assert!(!b.painted_text().contains("Xabar"));
}
