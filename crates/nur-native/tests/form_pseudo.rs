//! Form selektorlari: `:valid`/`:invalid`, `:in-range`/`:out-of-range`,
//! `:indeterminate`, `:default`, `:lang()`, `:dir()`, `:open`.

use nur::backend::Backend as _;
use nur::el;
use nur_native::{Headless, Options};

fn input(id: &str, ty: &str) -> nur::El {
    el("input").attr("id", id).attr("type", ty)
}

#[test]
fn form_states() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 900), || {
        el("div")
            .child(
                el("form")
                    .attr("id", "f")
                    .child(input("e1", "email").attr("value", "a@b.uz"))
                    .child(input("e2", "email").attr("value", "yomon"))
                    .child(input("r1", "text").attr("required", ""))
                    .child(
                        input("n1", "number")
                            .attr("min", "1")
                            .attr("max", "5")
                            .attr("value", "9"),
                    )
                    .child(
                        input("n2", "number")
                            .attr("min", "1")
                            .attr("max", "5")
                            .attr("value", "3"),
                    )
                    .child(
                        input("m1", "text")
                            .attr("minlength", "4")
                            .attr("value", "abc"),
                    )
                    .child(input("u1", "url").attr("value", "https://x.uz")),
            )
            .child(
                el("form")
                    .attr("id", "g")
                    .child(input("c1", "checkbox").attr("checked", ""))
                    .child(input("ra", "radio").attr("name", "q"))
                    .child(input("rb", "radio").attr("name", "q")),
            )
            .child(
                el("p")
                    .attr("lang", "uz-Latn")
                    .child(el("span").attr("id", "l1").child("salom")),
            )
            .child(
                el("p")
                    .attr("dir", "rtl")
                    .child(el("span").attr("id", "d1").child("x")),
            )
            .child(
                el("details")
                    .attr("id", "o1")
                    .attr("open", "")
                    .child(el("summary").child("s")),
            )
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "input, span, details, form { display: block; width: 10px; height: 10px; }
         input:valid { width: 20px } input:invalid { width: 30px }
         input:in-range { height: 21px } input:out-of-range { height: 31px }
         form:invalid { width: 40px } form:valid { width: 50px }
         input:default { height: 41px }
         input:indeterminate { width: 60px }
         span:lang(uz) { width: 70px } span:dir(rtl) { width: 80px }
         details:open { width: 90px }",
    );
    h.settle();
    let size = |id: &str| {
        let n = h.backend.find_by_attr("id", id).expect(id);
        let r = h.backend.rect_of(n).expect(id);
        (r.w, r.h)
    };
    assert_eq!(size("e1").0, 20.0, "to'g'ri email");
    assert_eq!(size("e2").0, 30.0, "noto'g'ri email");
    assert_eq!(size("r1").0, 30.0, "required bo'sh");
    assert_eq!(size("n1"), (30.0, 31.0), "oraliqdan tashqari");
    assert_eq!(size("n2"), (20.0, 21.0), "oraliqda");
    assert_eq!(size("m1").0, 30.0, "minlength");
    assert_eq!(size("u1").0, 20.0, "url");
    assert_eq!(size("f").0, 40.0, "form:invalid");
    assert_eq!(size("g").0, 50.0, "form:valid");
    assert_eq!(size("c1").1, 41.0, ":default");
    assert_eq!(size("ra").0, 60.0, "guruhda tanlov yo'q — indeterminate");
    assert_eq!(size("l1").0, 70.0, ":lang(uz) prefiks");
    assert_eq!(size("d1").0, 80.0, ":dir(rtl)");
    assert_eq!(size("o1").0, 90.0, ":open");
}

#[test]
fn field_sizing_content() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(600, 400), || {
        el("div")
            .child(el("input").attr("id", "short").attr("value", "Hi"))
            .child(
                el("input")
                    .attr("id", "long")
                    .attr("value", "Ancha uzunroq matn qiymati"),
            )
            .child(el("input").attr("id", "plain").attr("value", "Hi"))
            .child(
                el("textarea")
                    .attr("id", "ta")
                    .attr("rows", "2")
                    .attr("value", "a\nb\nc\nd"),
            )
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "#short, #long, #ta { field-sizing: content } input, textarea { padding: 0; border: 0 }",
    );
    h.settle();
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    assert!(r("short").w < 40.0, "{:?}", r("short"));
    assert!(r("long").w > r("short").w * 4.0);
    assert!(r("plain").w >= 150.0);
    // 4 qator (rows=2 dan qat'i nazar).
    assert!(r("ta").h > r("short").h * 3.0, "{:?}", r("ta"));
}
