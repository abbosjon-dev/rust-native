//! `white-space: pre / pre-wrap / pre-line` va `<br>`.

use nur::el;
use nur_native::{Headless, Options};

fn painted(view: impl Fn() -> nur::El + 'static) -> Option<String> {
    let h = Headless::new(&Options::new("t").ephemeral().size(300, 300), move || {
        el("div").style("width", "260px").child(view())
    })?;
    h.settle();
    Some(h.backend.painted_text())
}

#[test]
fn pre_keeps_spaces_and_newlines() {
    let Some(t) = painted(|| el("pre").child("fn main() {\n    a  b\n\n}")) else {
        return;
    };
    assert_eq!(
        t, "fn main() {\n    a  b\n}",
        "bo'shliqlar va qatorlar saqlangan"
    );
}

#[test]
fn pre_line_collapses_spaces_but_breaks() {
    let Some(t) = painted(|| {
        el("p")
            .style("white-space", "pre-line")
            .child("bir   ikki\nuch")
    }) else {
        return;
    };
    assert_eq!(t, "bir ikki\nuch");
}

#[test]
fn br_breaks_line_and_normal_collapses_newlines() {
    let Some(t) = painted(|| {
        el("p")
            .child("birinchi")
            .child(el("br"))
            .child("ikkinchi\nuchinchi")
    }) else {
        return;
    };
    assert_eq!(t, "birinchi\nikkinchi uchinchi");
}

#[test]
fn empty_lines_take_height() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 300), || {
        el("div").style("line-height", "20px").child(
            el("div")
                .attr("id", "a")
                .style("white-space", "pre")
                .child("x\n\n\ny"),
        )
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    assert_eq!(
        b.rect_of(b.find_by_attr("id", "a").unwrap()).unwrap().h,
        80.0,
        "4 qator"
    );
}
