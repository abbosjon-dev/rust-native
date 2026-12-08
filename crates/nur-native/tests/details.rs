//! `<details>`/`<summary>` va `<progress>`/`<meter>`.

use std::cell::Cell;
use std::rc::Rc;

use nur::el;
use nur_native::{Headless, Options};

#[test]
fn details_toggle() {
    let toggles = Rc::new(Cell::new(0));
    let t = toggles.clone();
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 200), move || {
        let t = t.clone();
        el("div")
            .child(
                el("details")
                    .attr("id", "d")
                    .on("toggle", move |_| t.set(t.get() + 1))
                    .child(el("summary").attr("id", "s").child("Batafsil"))
                    .child("yashirin matn")
                    .child(el("p").attr("id", "p").child("Ichki xatboshi")),
            )
            .child(el("div").attr("id", "after").style("height", "10px"))
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    let text = b.painted_text();
    assert!(text.contains("▸ Batafsil"), "{text}");
    assert!(
        !text.contains("yashirin") && !text.contains("Ichki"),
        "{text}"
    );
    let closed = b.rect_of(b.find_by_attr("id", "after").unwrap()).unwrap().y;

    assert!(h.click(b.find_by_attr("id", "s").unwrap()));
    h.settle();
    let text = b.painted_text();
    assert!(
        text.contains("▾ Batafsil") && text.contains("yashirin") && text.contains("Ichki"),
        "{text}"
    );
    let open = b.rect_of(b.find_by_attr("id", "after").unwrap()).unwrap().y;
    assert!(open > closed + 20.0, "{closed} → {open}");
    assert_eq!(toggles.get(), 1);
    if let Ok(dir) = std::env::var("NUR_SHOTS") {
        h.save_png(&format!("{dir}/details.png")).unwrap();
    }

    // Ichki xatboshini bosish yopmaydi; summary yana bosilsa — yopiladi.
    assert!(h.click(b.find_by_attr("id", "p").unwrap()));
    h.settle();
    assert!(b.painted_text().contains("Ichki"));
    assert!(h.click(b.find_by_attr("id", "s").unwrap()));
    h.settle();
    assert!(!b.painted_text().contains("Ichki"));
    assert_eq!(toggles.get(), 2);
}

#[test]
fn details_open_attr_and_no_marker() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 200), || {
        el("details")
            .attr("open", "")
            .child(el("summary").style("list-style", "none").child("Sarlavha"))
            .child("ko'rinadi")
    }) else {
        return;
    };
    h.settle();
    let text = h.backend.painted_text();
    assert!(
        text.contains("Sarlavha") && !text.contains('▸') && !text.contains('▾'),
        "{text}"
    );
    assert!(text.contains("ko'rinadi"), "{text}");
}

fn count(
    c: &nur_native::raster::Canvas,
    x0: usize,
    x1: usize,
    y: usize,
    f: impl Fn(u32, u32, u32) -> bool,
) -> usize {
    (x0..x1)
        .filter(|&x| {
            let p = c.px[y * c.w + x];
            f((p >> 16) & 255, (p >> 8) & 255, p & 255)
        })
        .count()
}

#[test]
fn progress_and_meter() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 120), || {
        el("div")
            .style("background", "white")
            .style("font-size", "16px")
            .child(
                el("div").child(
                    el("progress")
                        .attr("id", "p")
                        .attr("value", "30")
                        .attr("max", "100"),
                ),
            )
            .child(el("div").child(el("meter").attr("id", "good").attr("value", "0.5")))
            .child(
                el("div").child(
                    el("meter")
                        .attr("id", "bad")
                        .attr("value", "90")
                        .attr("max", "100")
                        .attr("low", "20")
                        .attr("high", "80")
                        .attr("optimum", "10"),
                ),
            )
    }) else {
        return;
    };
    h.settle();
    if let Ok(dir) = std::env::var("NUR_SHOTS") {
        h.save_png(&format!("{dir}/meter.png")).unwrap();
    }
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    let p = r("p");
    assert_eq!((p.w, p.h), (160.0, 16.0));
    assert_eq!(r("good").w, 80.0);
    let c = h.render();
    let row = |rect: nur_native::layout::Rect| (rect.y + rect.h / 2.0) as usize;
    let (x0, x1) = (p.x as usize + 2, (p.x + p.w) as usize - 2);
    let blue = count(&c, x0, x1, row(p), |r, g, b| b > 150 && r < 100 && g < 150);
    assert!((40..=56).contains(&blue), "30% to'lgan: {blue}");
    let g = r("good");
    let green = count(&c, g.x as usize, (g.x + g.w) as usize, row(g), |r, g, b| {
        g > 100 && r < 60 && b < 60
    });
    assert!((36..=42).contains(&green), "yarmi yashil: {green}");
    let bad = r("bad");
    let red = count(
        &c,
        bad.x as usize,
        (bad.x + bad.w) as usize,
        row(bad),
        |r, g, b| r > 150 && g < 80 && b < 80,
    );
    assert!(red > 65, "optimumdan uzoq — qizil: {red}");
}

#[test]
fn summary_keyboard() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 200), || {
        el("details")
            .child(el("summary").child("Ochish"))
            .child("ichki")
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    b.key("Tab", None, false, false);
    b.key("Enter", None, false, false);
    h.settle();
    assert!(b.painted_text().contains("ichki"));
    b.key(" ", Some(' '), false, false);
    h.settle();
    assert!(!b.painted_text().contains("ichki"));
}
