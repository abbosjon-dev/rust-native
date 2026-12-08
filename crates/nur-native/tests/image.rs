//! `<img>` / `Image`: PNG fayl va `data:` URL, tabiiy o'lcham, `object-fit`, radius.

use nur::prelude::*;
use nur_native::{Headless, Options};

/// 4×2 rasm: chap yarmi qizil, o'ng yarmi ko'k.
fn sample_png() -> String {
    let mut rgba = Vec::new();
    for _y in 0..2 {
        for x in 0..4 {
            rgba.extend_from_slice(if x < 2 {
                &[255, 0, 0, 255]
            } else {
                &[0, 0, 255, 255]
            });
        }
    }
    // Testlar parallel ishlaydi: har chaqiruvga alohida fayl.
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("nur-img-{}-{n}.png", std::process::id()));
    std::fs::write(&path, nur_native::png::encode_rgba(4, 2, &rgba)).unwrap();
    path.to_string_lossy().into_owned()
}

fn render(view: impl Fn() -> View + 'static) -> Option<Headless> {
    let h = Headless::new(&Options::new("t").ephemeral().size(200, 200), move || {
        el("div")
            .style("padding", "10px")
            .style("background", "white")
            .child(view())
    })?;
    h.settle();
    Some(h)
}

fn px(h: &Headless, x: usize, y: usize) -> (u32, u32, u32) {
    let c = h.render();
    let p = c.px[y * c.w + x];
    ((p >> 16) & 255, (p >> 8) & 255, p & 255)
}

#[test]
fn natural_size_and_fill() {
    let src = sample_png();
    let s2 = src.clone();
    let Some(h) = render(move || Image::new(s2.as_str()).into_view()) else {
        return;
    };
    let img = h.backend.find_by_tag("img").expect("img");
    let r = h.backend.rect_of(img).expect("ko'rinadi");
    assert_eq!((r.w, r.h), (4.0, 2.0), "tabiiy o'lcham");
    // Kenglik berilsa — balandlik nisbatdan.
    let Some(h) = render(move || Image::new(src.as_str()).width(80.0).into_view()) else {
        return;
    };
    let img = h.backend.find_by_tag("img").expect("img");
    let r = h.backend.rect_of(img).expect("ko'rinadi");
    assert_eq!((r.w, r.h), (80.0, 40.0));
    assert_eq!(px(&h, 20, 30), (255, 0, 0));
    assert_eq!(px(&h, 80, 30), (0, 0, 255));
    // Kattalashtirish silliq: o'rtada qizil→ko'k o'tish (bilinear).
    let (r, _, b) = px(&h, 50, 30);
    assert!(r > 20 && b > 20, "{r} {b}");
}

#[test]
fn contain_cover_and_radius() {
    let src = sample_png();
    let s2 = src.clone();
    // Contain: 80×80 qutida 80×40 rasm o'rtada, tepasi va pasti bo'sh.
    let Some(h) = render(move || {
        Image::new(s2.as_str())
            .size(80.0, 80.0)
            .fit(BoxFit::Contain)
            .into_view()
    }) else {
        return;
    };
    assert_eq!(px(&h, 20, 15), (255, 255, 255), "tepasi bo'sh");
    assert_eq!(px(&h, 20, 50), (255, 0, 0));
    // Cover: 40×80 qutida faqat markaz (qizil va ko'k chegara) ko'rinadi.
    let s3 = src.clone();
    let Some(h) = render(move || {
        Image::new(s3.as_str())
            .size(40.0, 80.0)
            .fit(BoxFit::Cover)
            .into_view()
    }) else {
        return;
    };
    // 40× kattalashtirilgan: chegara silliq, lekin chap — qizilroq, o'ng — ko'kroq.
    let (l, r) = (px(&h, 12, 50), px(&h, 48, 50));
    assert!(l.0 > 200 && l.2 < 60, "{l:?}");
    assert!(r.2 > 200 && r.0 < 60, "{r:?}");
    assert_eq!(
        px(&h, 55, 50),
        (255, 255, 255),
        "qutidan tashqarisi kesilgan"
    );
    // Radius: doira — burchak bo'sh.
    let Some(h) = render(move || {
        Image::new(src.as_str())
            .size(80.0, 80.0)
            .fit(BoxFit::Cover)
            .radius(40.0)
            .into_view()
    }) else {
        return;
    };
    assert_eq!(px(&h, 12, 12), (255, 255, 255), "burchak kesilgan");
    let p = px(&h, 22, 50);
    assert!(p.0 > 240 && p.2 < 20, "{p:?}");
}

#[test]
#[ignore = "skrinshot: NUR_SHOTS=papka NUR_PHOTO=rasm.png cargo test -- --ignored"]
fn gallery_screenshot() {
    let (Ok(dir), Ok(photo)) = (std::env::var("NUR_SHOTS"), std::env::var("NUR_PHOTO")) else {
        return;
    };
    let h = Headless::new(
        &Options::new("t").ephemeral().size(360, 300).scale(2.0),
        move || {
            let p = photo.as_str();
            Padding::all(
                16,
                Column::new().spacing(12).children((
                    Row::new().spacing(12).children((
                        Image::new(p)
                            .size(56.0, 56.0)
                            .fit(BoxFit::Cover)
                            .radius(28.0),
                        Column::new().children((
                            Text::new("Nur rasmlari").title(),
                            Text::new("PNG va JPEG: fayl yoki data: URL"),
                        )),
                    )),
                    Row::new().spacing(12).children((
                        Image::new(p)
                            .size(150.0, 150.0)
                            .fit(BoxFit::Cover)
                            .radius(16.0),
                        Image::new(p).size(150.0, 150.0).fit(BoxFit::Contain),
                    )),
                )),
            )
            .into_view()
        },
    )
    .unwrap();
    h.settle();
    h.save_png(&format!("{dir}/image.png")).unwrap();
}

#[test]
fn object_position() {
    let src = sample_png();
    // Contain + `object-position: top`: 80×80 qutida rasm tepada, pasti bo'sh.
    let Some(h) = render(move || {
        el("img")
            .attr("src", src.as_str())
            .style("width", "80px")
            .style("height", "80px")
            .style("object-fit", "contain")
            .style("object-position", "top")
            .into_view()
    }) else {
        return;
    };
    assert_eq!(px(&h, 20, 15), (255, 0, 0), "tepada rasm");
    assert_eq!(px(&h, 20, 75), (255, 255, 255), "pasti bo'sh");
}
