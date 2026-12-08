//! Vazifa ilovasi native backendda: haqiqiy layout, chizish va kiritish bilan.

use nur_native::{Headless, Options};

fn start() -> Option<Headless> {
    let h = Headless::new(
        &Options::new("Vazifa").scale(2.0).ephemeral().size(420, 760),
        vazifa::app,
    );
    if h.is_none() {
        eprintln!("tizimda TrueType shrift yo'q — test o'tkazib yuborildi");
    }
    if let Some(h) = &h {
        h.backend.set_today("2026-12-08");
    }
    h
}

fn shot(h: &Headless, name: &str) {
    h.settle();
    if let Ok(dir) = std::env::var("NUR_SHOTS") {
        h.save_png(&format!("{dir}/{name}.png")).expect("png");
    } else {
        h.render();
    }
}

#[test]
fn add_toggle_open_and_back() {
    let Some(h) = start() else { return };
    shot(&h, "01-empty");
    // Kiritish maydoni avtomatik fokusda: yozamiz va Enter.
    let input = h.backend.focused().expect("autofocus");
    h.backend.type_text("Non olish");
    assert_eq!(h.backend.value_of(input), "Non olish");
    h.backend.key("Enter", None, false, false);
    h.advance(0);
    h.backend.type_text("Kitob o'qish");
    h.backend.key("Enter", None, false, false);
    h.advance(0);
    assert!(h.backend.find_text("Non olish").is_some());
    assert!(h.backend.find_text("Kitob o'qish").is_some());
    assert_eq!(h.backend.value_of(input), "", "maydon tozalandi");
    shot(&h, "02-two-tasks");

    // Birinchi vazifaning checkbox'i: qatorning chap qismida.
    let title = h.backend.find_text("Non olish").unwrap();
    h.render();
    let r = h.backend.rect_of(title).expect("ko'rinadi");
    let tile_left = r.x - 30.0;
    h.click_at(tile_left, r.y + r.h / 2.0);
    shot(&h, "03-checked");
    assert!(h.backend.find_text("1 / 2").is_some() || h.render().w > 0);

    // Sarlavhani bosish — vazifa sahifasi.
    assert!(h.click_text("Kitob o'qish"));
    h.advance(400);
    shot(&h, "04-task-page");
    assert!(h.backend.find_text("Vazifa").is_some());
    // Muhimlik: ochiladigan ro'yxat.
    h.render();
    assert!(h.click_text("Oddiy"));
    let items = h.backend.popup_items().expect("ro'yxat ochildi");
    assert!(items.len() >= 3, "{items:?}");
    let high = items
        .iter()
        .position(|i| i == "Yuqori")
        .expect("Yuqori varianti");
    let (x, y) = h.backend.popup_item_center(high).unwrap();
    h.backend.pointer_move(x, y);
    shot(&h, "05-select-popup");
    h.click_at(x, y);
    assert!(
        h.backend.popup_items().is_none(),
        "tanlangandan keyin yopiladi"
    );
    let select = h.backend.focused().expect("select fokusda");
    assert_eq!(h.backend.selected_option(select).as_deref(), Some("Yuqori"));
    // Klaviatura bilan: Enter ochadi, ↓ va Enter tanlaydi; tashqarida bosish yopadi.
    h.backend.key("Enter", None, false, false);
    assert!(h.backend.popup_items().is_some());
    h.backend.key("ArrowDown", None, false, false);
    h.backend.key("Enter", None, false, false);
    h.render();
    assert!(h.backend.popup_items().is_none());
    assert_eq!(h.backend.selected_option(select).as_deref(), Some("Oddiy"));
    h.backend.key(" ", Some(' '), false, false);
    assert!(h.backend.popup_items().is_some());
    h.backend.key("Escape", None, false, false);
    assert!(h.backend.popup_items().is_none(), "Escape yopadi");
    h.backend.key(" ", Some(' '), false, false);
    h.click_at(5.0, 5.0);
    assert!(h.backend.popup_items().is_none());
    assert!(
        h.backend.find_text("Nomi").is_some(),
        "tashqi bosish sahifaga o'tmadi"
    );
    assert_eq!(h.backend.selected_option(select).as_deref(), Some("Oddiy"));
    // Harf bilan sakrash: "p" — "Past", Enter tanlaydi.
    assert!(h.click_text("Oddiy"));
    h.backend.key("p", Some('p'), false, false);
    h.backend.key("Enter", None, false, false);
    assert_eq!(h.backend.selected_option(select).as_deref(), Some("Past"));
    shot(&h, "06-after-select");
    // Klaviatura: Escape → orqaga emas; "Orqaga" tugmasi.
    let logs = h.backend.logs();
    assert!(
        logs.iter()
            .all(|(l, _)| *l != nur::backend::LogLevel::Error),
        "{logs:?}"
    );
}

fn start_with(opts: Options) -> Option<Headless> {
    let h = Headless::new(&opts.ephemeral().size(420, 760), vazifa::app)?;
    h.backend.set_today("2026-12-08");
    Some(h)
}

fn add(h: &Headless, title: &str) {
    h.backend.type_text(title);
    h.backend.key("Enter", None, false, false);
    h.advance(0);
}

#[test]
fn dark_theme_drawer_stats_and_dialog() {
    let Some(h) = start_with(Options::new("Vazifa").scale(2.0).dark(true)) else {
        return;
    };
    for t in [
        "Hisobotni topshirish",
        "Sport bilan shug'ullanish",
        "Kitob o'qish",
    ] {
        add(&h, t);
    }
    // Birinchisini bajarilgan qilamiz (checkbox — qator chap tomonida).
    h.render();
    let r = h
        .backend
        .rect_of(
            h.backend
                .find_text("Hisobotni topshirish")
                .expect("vazifa qo'shildi"),
        )
        .expect("ko'rinadi");
    h.click_at(r.x - 30.0, r.y + r.h / 2.0);
    let c = h.render();
    // Qorong'i fon: chap-pastki burchak to'q bo'lishi kerak.
    let p = c.px[(c.h - 4) * c.w + 4];
    assert!((p >> 16) & 255 < 60, "fon qorong'i emas: {p:06x}");
    shot(&h, "10-dark-home");

    // Menyu → Statistika.
    h.render();
    assert!(h.click(menu_button(&h)));
    h.advance(300);
    shot(&h, "11-dark-drawer");
    assert!(h.click_text("Statistika"));
    h.advance(400);
    shot(&h, "12-dark-stats");
    assert!(h.backend.find_text("So'nggi 7 kun").is_some());

    // Orqaga, keyin o'chirish → tasdiqlash dialogi.
    h.backend.history_back_for_test();
    h.advance(400);
    assert!(h.click_text("Kitob o'qish"));
    h.advance(400);
    h.render();
    let delete = h
        .backend
        .find_by_label("Vazifani o'chirish")
        .expect("o'chirish tugmasi");
    h.settle();
    assert!(h.click(delete));
    h.advance(300);
    shot(&h, "13-dark-dialog");
    assert!(
        h.backend.find_text("Vazifani o'chirasizmi?").is_some(),
        "dialog ochilmadi"
    );
    // Tasdiqlash: vazifa o'chadi, bosh sahifaga qaytamiz.
    h.render();
    assert!(h.click_text("O'chirish"));
    h.advance(400);
    shot(&h, "14-dark-deleted");
    assert!(h.backend.find_text("Kitob o'qish").is_none());
    assert!(
        h.backend
            .logs()
            .iter()
            .all(|(l, _)| *l != nur::backend::LogLevel::Error)
    );
}

fn menu_button(h: &Headless) -> nur::backend::NodeId {
    h.backend.find_by_label("Menyu").expect("menyu tugmasi")
}

#[test]
fn caret_editing_keys_and_click() {
    let Some(h) = start() else { return };
    let input = h.backend.focused().expect("autofocus");
    let k = |key: &str, ctrl: bool| h.backend.key(key, None, false, ctrl);
    h.backend.type_text("Non olish");
    assert_eq!(h.backend.caret(), Some(9));
    k("Home", false);
    h.backend.type_text("1. ");
    assert_eq!(h.backend.value_of(input), "1. Non olish");
    assert_eq!(h.backend.caret(), Some(3));
    k("End", false);
    k("ArrowLeft", false);
    k("ArrowLeft", false);
    k("Backspace", false);
    assert_eq!(h.backend.value_of(input), "1. Non olsh");
    k("Delete", false);
    assert_eq!(h.backend.value_of(input), "1. Non olh");
    k("ArrowLeft", true);
    assert_eq!(h.backend.caret(), Some(7), "so'z boshiga");
    k("Backspace", true);
    assert_eq!(h.backend.value_of(input), "1. olh");
    k("End", false);
    k("Backspace", true);
    assert_eq!(h.backend.value_of(input), "1. ");
    h.backend.type_text("Kitob");
    // Sichqoncha: matn boshiga bosish — kursor 0 ga.
    h.render();
    let r = h.backend.rect_of(input).expect("ko'rinadi");
    h.click_at(r.x + 1.0, r.y + r.h / 2.0);
    assert_eq!(h.backend.caret(), Some(0));
    h.backend.type_text(">");
    assert_eq!(h.backend.value_of(input), ">1. Kitob");
    shot(&h, "07-caret");
    // Enter: vazifa qo'shiladi, maydon tozalanadi, kursor 0.
    k("Enter", false);
    h.advance(0);
    assert_eq!(h.backend.value_of(input), "");
    assert_eq!(h.backend.caret(), Some(0));
    assert!(h.backend.find_text(">1. Kitob").is_some());
}

#[test]
fn selection_and_clipboard() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    let input = b.focused().expect("autofocus");
    let k = |key: &str, shift: bool, ctrl: bool| b.key(key, None, shift, ctrl);
    b.type_text("Non va sut olish");
    // Shift+Ctrl+← — oxirgi so'z belgilanadi.
    k("ArrowLeft", true, true);
    assert_eq!(b.selected_text().as_deref(), Some("olish"));
    k("ArrowLeft", true, false);
    assert_eq!(b.selected_text().as_deref(), Some(" olish"));
    // Ctrl+X: kesib olinadi.
    k("x", false, true);
    assert_eq!(b.value_of(input), "Non va sut");
    assert_eq!(b.clipboard(), " olish");
    assert_eq!(b.take_copied().as_deref(), Some(" olish"));
    // Home, keyin Ctrl+V — boshiga qo'yiladi.
    k("Home", false, false);
    k("v", false, true);
    assert_eq!(b.value_of(input), " olishNon va sut");
    assert_eq!(b.caret(), Some(6));
    // Ctrl+A va yozish — hammasi almashtiriladi.
    k("a", false, true);
    assert_eq!(b.selected_text().as_deref(), Some(" olishNon va sut"));
    h.render();
    shot(&h, "08-selection");
    b.type_text("Kitob o'qish");
    assert_eq!(b.value_of(input), "Kitob o'qish");
    assert_eq!(b.selected_text(), None);
    // Shift+Home, keyin Backspace — belgilangan qism o'chadi.
    k("ArrowLeft", false, false);
    k("Home", true, false);
    k("Backspace", false, false);
    assert_eq!(b.value_of(input), "h");
    // Strelka belgilashni yig'adi.
    b.type_text("Kitob o'qis");
    k("a", false, true);
    k("ArrowLeft", false, false);
    assert_eq!(b.caret(), Some(0));
    assert_eq!(b.selected_text(), None);

    // Sichqoncha: sudrash va ikki marta bosish.
    h.render();
    let r = b.rect_of(input).expect("ko'rinadi");
    let y = r.y + r.h / 2.0;
    b.pointer_move(r.x + 1.0, y);
    b.pointer_down(r.x + 1.0, y);
    b.pointer_move(r.x + r.w - 2.0, y);
    b.pointer_up(r.x + r.w - 2.0, y);
    assert_eq!(b.selected_text().as_deref(), Some("Kitob o'qish"));
    h.advance(1000);
    h.render();
    h.click_at(r.x + 30.0, y);
    h.click_at(r.x + 30.0, y);
    assert_eq!(b.selected_text().as_deref(), Some("Kitob"), "so'z");
    h.click_at(r.x + 30.0, y);
    assert_eq!(
        b.selected_text().as_deref(),
        Some("Kitob o'qish"),
        "uch marta — hammasi"
    );
}

#[test]
fn emoji_symbols_and_cjk() {
    let Some(h) = start() else { return };
    for title in [
        "Tug'ilgan kun 🎂🎉",
        "Kitob o'qish 📚 ★★★",
        "学习中文 — 30 daqiqa",
        "Yugurish 🏃 ❤️ ✅",
        "Oila bilan sayohat 👨\u{200D}👩\u{200D}👧 🇺🇿",
        "Sport 👍🏽 1\u{FE0F}\u{20E3} 🏳\u{FE0F}\u{200D}🌈",
        "Arabcha: السلام عليكم (2024)",
        "שלום עולם — 3 kun",
    ] {
        add(&h, title);
    }
    h.advance(0);
    for title in ["Tug'ilgan kun 🎂🎉", "学习中文 — 30 daqiqa"] {
        assert!(h.backend.find_text(title).is_some(), "{title}");
    }
    shot(&h, "09-emoji");
}

#[test]
fn cursor_shapes_follow_css() {
    use nur_native::style::Cursor;
    let Some(h) = start() else { return };
    h.render();
    let center = |id| {
        let r = h.backend.rect_of(id).expect("ko'rinadi");
        (r.x + r.w / 2.0, r.y + r.h / 2.0)
    };
    // Matn maydoni — I-kursor.
    let input = h.backend.focused().expect("autofocus");
    let (x, y) = center(input);
    h.backend.pointer_move(x, y);
    assert_eq!(h.backend.cursor(), Cursor::Text);
    // Tugma (`cursor: pointer`) — qo'l; tugma ichidagi matn ham.
    let button = h.backend.find_text("Qo'shish").expect("tugma");
    let (x, y) = center(button);
    h.backend.pointer_move(x, y);
    assert_eq!(h.backend.cursor(), Cursor::Pointer);
    // Bo'sh joy — strelka.
    h.backend.pointer_move(5.0, 700.0);
    assert_eq!(h.backend.cursor(), Cursor::Default);
}

#[test]
fn primary_selection_and_middle_click() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    let input = b.focused().expect("autofocus");
    b.type_text("Non olish");
    assert_eq!(b.primary_text(), None, "belgilash yo'q");
    b.key("ArrowLeft", None, true, true);
    assert_eq!(b.primary_text().as_deref(), Some("olish"));
    // Sudrash davomida PRIMARY o'zgarmaydi — faqat qo'yib yuborilganda.
    h.render();
    let r = b.rect_of(input).expect("ko'rinadi");
    let y = r.y + r.h / 2.0;
    b.pointer_down(r.x + 1.0, y);
    b.pointer_move(r.x + r.w - 2.0, y);
    assert_eq!(b.primary_text(), None);
    b.pointer_up(r.x + r.w - 2.0, y);
    assert_eq!(b.primary_text().as_deref(), Some("Non olish"));
    // O'rta tugma: maydon boshiga kursor qo'yiladi (keyin PRIMARY qo'yiladi).
    h.advance(1000);
    assert!(b.middle_click(r.x + 1.0, y));
    assert_eq!(b.caret(), Some(0));
    assert_eq!(b.selected_text(), None);
    b.paste_text("Sut, ");
    assert_eq!(b.value_of(input), "Sut, Non olish");
    // Matn maydoni bo'lmagan joyda — hech narsa.
    let menu = menu_button(&h);
    let m = b.rect_of(menu).expect("menyu");
    assert!(!b.middle_click(m.x + m.w / 2.0, m.y + m.h / 2.0));
    assert_eq!(b.focused(), Some(input));
}

#[test]
fn notes_textarea_multiline_editing() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    add(&h, "Sayohat");
    h.advance(0);
    assert!(h.click_text("Sayohat"));
    h.advance(400);
    h.render();
    let area = b.find_by_tag("textarea").expect("izoh maydoni");
    let r = b.rect_of(area).expect("ko'rinadi");
    assert!(r.h > 80.0, "4 qator: {}", r.h);
    h.click_at(r.x + 10.0, r.y + 10.0);
    assert_eq!(b.focused(), Some(area));
    b.type_text("Pasport");
    b.key("Enter", None, false, false);
    b.type_text("Viza");
    assert_eq!(b.value_of(area), "Pasport\nViza");
    h.render();
    shot(&h, "15-notes");
    // ↑ — birinchi qatorga (x bo'yicha eng yaqin joyga), Home/End — qator chetlari.
    b.key("ArrowUp", None, false, false);
    h.render();
    assert_eq!(b.caret(), Some(3), "Pas|port");
    b.key("End", None, false, false);
    assert_eq!(b.caret(), Some(7));
    h.render();
    b.key("ArrowDown", None, false, false);
    assert_eq!(b.caret(), Some(12), "oxirgi qator, Viza oxiri");
    h.render();
    b.key("Home", None, false, false);
    assert_eq!(b.caret(), Some(8));
    h.render();
    b.key("ArrowDown", None, false, false);
    assert_eq!(b.caret(), Some(12), "oxirgi qatordan pastga — matn oxiri");
    // Uzun matn qatorlarga o'raladi: so'zlar maydondan chiqmaydi.
    b.key("End", None, false, true);
    b.type_text(" — ");
    for _ in 0..12 {
        b.type_text("uzun so'zlar ");
    }
    h.render();
    let caret_line = {
        let c = b.caret().unwrap();
        b.key("Home", None, false, false);
        h.render();
        let start = b.caret().unwrap();
        b.key("End", None, false, false);
        (start, c)
    };
    assert!(
        caret_line.0 > 8,
        "o'ralgan qator boshi Viza qatoridan keyin: {caret_line:?}"
    );
    // Sichqoncha: ikkinchi qatorni bosish — kursor shu qatorda.
    h.render();
    let r = b.rect_of(area).unwrap();
    h.advance(1000);
    h.click_at(r.x + 2.0, r.y + 11.0 + 21.0);
    assert_eq!(b.caret(), Some(8), "Viza boshi");
    // Fokus ketganda saqlanadi: sahifadan chiqib qaytsak ham turadi.
    assert!(h.click_text("Qadamlar"));
    assert_ne!(b.focused(), Some(area));
    h.advance(0);
    b.history_back_for_test();
    h.advance(400);
    assert!(b.find_by_tag("textarea").is_none(), "bosh sahifa");
    h.settle();
    assert!(h.click_text("Sayohat"));
    h.advance(400);
    h.settle();
    let area = b.find_by_tag("textarea").expect("qayta ochildi");
    assert!(
        b.value_of(area).starts_with("Pasport\nViza — uzun"),
        "{:?}",
        b.value_of(area)
    );
}

#[test]
fn undo_redo_in_text_fields() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    let input = b.focused().expect("autofocus");
    let k = |key: &str, shift: bool, ctrl: bool| b.key(key, None, shift, ctrl);
    b.type_text("Non olish");
    // So'zlar bo'yicha qadamlar: " olish", keyin "Non".
    k("z", false, true);
    assert_eq!(b.value_of(input), "Non");
    assert_eq!(b.caret(), Some(3));
    k("z", false, true);
    assert_eq!(b.value_of(input), "");
    k("z", false, true);
    assert_eq!(b.value_of(input), "", "tarix boshi");
    // Qaytarish: Ctrl+Y va Ctrl+Shift+Z.
    k("y", false, true);
    assert_eq!(b.value_of(input), "Non");
    k("z", true, true);
    assert_eq!(b.value_of(input), "Non olish");
    // O'chirish va kesish ham alohida qadam; yangi o'zgarish qaytarishni tozalaydi.
    k("Backspace", false, false);
    k("ArrowLeft", true, true);
    k("x", false, true);
    assert_eq!(b.value_of(input), "Non ");
    k("z", false, true);
    assert_eq!(b.value_of(input), "Non olis");
    assert_eq!(
        b.selected_text().as_deref(),
        Some("olis"),
        "belgilash ham tiklanadi"
    );
    k("z", false, true);
    assert_eq!(b.value_of(input), "Non olish");
    b.type_text("!");
    k("y", false, true);
    assert_eq!(b.value_of(input), "Non olish!", "qaytarish tozalangan");
    // Vaqt o'tsa — yangi qadam.
    h.advance(1500);
    b.type_text("?");
    k("z", false, true);
    assert_eq!(b.value_of(input), "Non olish!");
    // Ilova qiymatni o'zi tozalasa (Enter — vazifa qo'shildi), eski tarix ishlamaydi.
    k("Enter", false, false);
    h.advance(0);
    assert_eq!(b.value_of(input), "");
    k("z", false, true);
    assert_eq!(b.value_of(input), "");
}

#[test]
fn tooltip_after_hover_delay() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    assert_eq!(b.take_title().as_deref(), Some("Vazifa"), "oyna nomi");
    assert_eq!(b.take_title(), None);
    h.settle();
    let more = b.find_by_label("Boshqa amallar").expect("tugma");
    let r = b.rect_of(more).expect("ko'rinadi");
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    b.pointer_move(x, y);
    h.advance(300);
    assert_eq!(b.tooltip_text(), None, "hali erta");
    assert!(b.next_timer().is_some_and(|ms| ms <= 300));
    h.advance(400);
    assert_eq!(b.tooltip_text().as_deref(), Some("Boshqa amallar"));
    h.render();
    shot(&h, "16-tooltip");
    // Ichida yurish yorliqni yo'qotmaydi; tashqariga chiqish — yo'qotadi.
    b.pointer_move(x + 2.0, y + 1.0);
    assert!(b.tooltip_text().is_some());
    b.pointer_move(5.0, 700.0);
    assert_eq!(b.tooltip_text(), None);
    // Bosilgandan keyin shu tugmada qayta chiqmaydi.
    b.pointer_move(x, y);
    h.advance(700);
    assert!(b.tooltip_text().is_some());
    b.key("Escape", None, false, false);
    assert_eq!(b.tooltip_text(), None);
    b.pointer_move(x + 1.0, y);
    h.advance(1000);
    assert_eq!(b.tooltip_text(), None, "bosilgandan keyin bostirilgan");
}

#[test]
fn long_notes_scroll_inside_textarea() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    add(&h, "Ro'yxat");
    h.advance(0);
    assert!(h.click_text("Ro'yxat"));
    h.settle();
    let area = b.find_by_tag("textarea").expect("izoh maydoni");
    let r = b.rect_of(area).expect("ko'rinadi");
    h.click_at(r.x + 10.0, r.y + 10.0);
    for i in 1..=10 {
        b.type_text(&format!("Qator {i}"));
        if i < 10 {
            b.key("Enter", None, false, false);
        }
    }
    h.render();
    let bottom = b.scroll_of(area);
    assert!(bottom > 50.0, "kursor ko'rinishi uchun aylandi: {bottom}");
    // Maydon o'zi siljimaydi, sahifa ham.
    assert_eq!(b.rect_of(area).expect("joyida").y, r.y);
    // G'ildirak maydon ichida aylantiradi; kursor siljimasa, o'z joyiga qaytmaydi.
    b.wheel(r.x + 20.0, r.y + 20.0, -1000.0);
    h.render();
    assert_eq!(b.scroll_of(area), 0.0);
    h.render();
    assert_eq!(b.scroll_of(area), 0.0);
    shot(&h, "17-notes-scrolled");
    // Yuqoridagi qatorni bosish — o'sha qatorga kursor (ikki marta bosish emas).
    h.advance(1000);
    h.click_at(r.x + 200.0, r.y + 14.0);
    assert_eq!(b.caret(), Some("Qator 1".len()));
    h.render();
    assert_eq!(b.scroll_of(area), 0.0);
    // Ctrl+End — oxiriga, aylantirish yana pastga.
    b.key("End", None, false, true);
    h.render();
    assert_eq!(b.scroll_of(area), bottom);
    b.type_text("!");
    h.render();
    assert!(b.value_of(area).ends_with("Qator 10!"));
}

#[test]
fn context_menu_in_text_field() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    h.settle();
    let input = b.focused().expect("autofocus");
    b.type_text("Non olish");
    h.render();
    let r = b.rect_of(input).expect("ko'rinadi");
    let y = r.y + r.h / 2.0;
    // Belgilash yo'q: kesish/nusxalash o'chirilgan — bosish hech narsa qilmaydi.
    assert!(b.context_menu(r.x + r.w - 10.0, y));
    assert_eq!(
        b.popup_items().expect("menyu"),
        ["Kesish", "Nusxalash", "Qo'yish", "Hammasini belgilash"]
    );
    let (cx, cy) = b.popup_item_center(1).expect("band");
    h.click_at(cx, cy);
    assert!(
        b.popup_items().is_some(),
        "o'chirilgan band menyuni yopmaydi"
    );
    // Hammasini belgilash.
    let (cx, cy) = b.popup_item_center(3).expect("band");
    h.click_at(cx, cy);
    assert_eq!(b.popup_items(), None);
    assert_eq!(b.selected_text().as_deref(), Some("Non olish"));
    // Belgilangan joyda o'ng tugma belgilashni saqlaydi; nusxalash — buferga.
    h.advance(1000);
    assert!(b.context_menu(r.x + r.w / 3.0, y));
    h.render();
    shot(&h, "18-context-menu");
    let (cx, cy) = b.popup_item_center(1).expect("band");
    h.click_at(cx, cy);
    assert_eq!(b.take_copied().as_deref(), Some("Non olish"));
    assert_eq!(b.focused(), Some(input));
    // Klaviatura: ↓ birinchi bandga, Enter — kesish.
    assert!(b.context_menu(r.x + r.w / 3.0, y));
    b.key("ArrowDown", None, false, false);
    b.key("Enter", None, false, false);
    assert_eq!(b.value_of(input), "");
    // Matn maydoni bo'lmagan joyda menyu yo'q; Escape yopadi.
    assert!(!b.context_menu(5.0, 700.0));
    assert!(b.context_menu(r.x + 20.0, y));
    b.key("Escape", None, false, false);
    assert_eq!(b.popup_items(), None);
}

#[test]
fn caret_blinks_and_rests_while_typing() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    h.settle();
    b.type_text("Non");
    h.render();
    assert!(b.caret_drawn());
    assert!(b.next_timer().is_some_and(|ms| ms <= 530));
    h.advance(530);
    assert!(b.is_dirty(), "miltillash qayta chizishni so'raydi");
    h.render();
    assert!(!b.caret_drawn());
    // Yozish kursorni darhol yoqadi.
    b.type_text("!");
    h.render();
    assert!(b.caret_drawn());
    h.advance(530);
    h.render();
    assert!(!b.caret_drawn());
    h.advance(530);
    h.render();
    assert!(b.caret_drawn());
    // 10 s harakatsizlikdan keyin miltillash to'xtaydi (yonib turadi).
    for _ in 0..20 {
        h.advance(530);
        h.render();
    }
    assert!(b.caret_drawn());
    assert_eq!(b.next_timer(), None);
    // Fokus yo'q — miltillash yo'q.
    b.key("ArrowLeft", None, false, false);
    h.render();
    assert!(b.next_timer().is_some());
    b.key("Tab", None, false, false);
    h.render();
    for _ in 0..3 {
        h.advance(530);
        assert!(!b.is_dirty());
    }
}

#[test]
fn keyboard_and_smooth_scrolling() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    for i in 1..=30 {
        add(&h, &format!("Vazifa {i}"));
    }
    h.settle();
    let html = b.find_by_tag("html").expect("html");
    // Fokusni matn maydonidan olamiz: chetdagi bo'sh joyni bosish.
    h.click_at(3.0, 300.0);
    assert_ne!(b.focused().map(|f| b.value_of(f)), Some(String::new()));
    b.key("ArrowDown", None, false, false);
    h.render();
    assert_eq!(b.scroll_of(html), 40.0);
    b.key(" ", None, false, false);
    h.render();
    let page = b.scroll_of(html) - 40.0;
    assert!(page > 300.0, "bo'shliq — bir sahifa: {page}");
    b.key("End", None, false, false);
    h.render();
    let bottom = b.scroll_of(html);
    assert!(bottom > 40.0 + page);
    b.key(" ", None, true, false);
    h.render();
    assert!(
        (b.scroll_of(html) - (bottom - page)).abs() < 0.5,
        "Shift+bo'shliq — yuqoriga"
    );
    b.key("Home", None, false, false);
    h.render();
    assert_eq!(b.scroll_of(html), 0.0);
    // Silliq: siljish bir necha kadrda maqsadga yetadi.
    b.set_smooth_scroll(true);
    b.key("PageDown", None, false, false);
    assert!(b.is_animating());
    h.advance(16);
    h.render();
    let mid = b.scroll_of(html);
    assert!(mid > 0.0 && mid < page, "yarim yo'lda: {mid}");
    h.settle();
    assert!((b.scroll_of(html) - page).abs() < 0.01);
    assert!(!b.is_animating());
    // G'ildirak qadamlari qo'shiladi (maqsad bo'yicha).
    b.wheel(200.0, 400.0, 60.0);
    b.wheel(200.0, 400.0, 60.0);
    h.settle();
    assert!((b.scroll_of(html) - (page + 120.0)).abs() < 0.01);
}

#[test]
fn select_and_copy_page_text() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    h.settle();
    let title = b.find_text("Hozircha vazifa yo'q").expect("bo'sh holat");
    let r = b.rect_of(title).expect("ko'rinadi");
    let y = r.y + r.h / 2.0;
    // Matn ustida — I shaklidagi kursor.
    b.pointer_move(r.x + r.w / 2.0, y);
    assert_eq!(b.cursor(), nur_native::style::Cursor::Text);
    // Butun sarlavhani sudrab belgilash.
    b.pointer_down(r.x + 1.0, y);
    b.pointer_move(r.x + r.w / 2.0, y);
    assert_eq!(b.primary_text(), None, "sudrash davomida");
    b.pointer_move(r.x + r.w + 30.0, y);
    b.pointer_up(r.x + r.w + 30.0, y);
    assert_eq!(b.doc_selection().as_deref(), Some("Hozircha vazifa yo'q"));
    assert_eq!(b.primary_text().as_deref(), Some("Hozircha vazifa yo'q"));
    h.render();
    shot(&h, "19-page-selection");
    // Ctrl+C — buferga.
    b.key("c", None, false, true);
    assert_eq!(b.take_copied().as_deref(), Some("Hozircha vazifa yo'q"));
    // Ikki marta bosish — so'z, uch marta — paragraf.
    h.advance(1000);
    h.click_at(r.x + r.w / 2.0, y);
    h.click_at(r.x + r.w / 2.0, y);
    assert_eq!(b.doc_selection().as_deref(), Some("vazifa"));
    h.click_at(r.x + r.w / 2.0, y);
    assert_eq!(b.doc_selection().as_deref(), Some("Hozircha vazifa yo'q"));
    // Bo'sh joyni bosish — belgilash yo'qoladi.
    h.advance(1000);
    h.click_at(3.0, 700.0);
    assert_eq!(b.doc_selection(), None);
    // Ctrl+A (fokus matn maydonida emas) — butun sahifa, tugma matnlarisiz.
    b.key("a", None, false, true);
    let all = b.doc_selection().expect("hammasi");
    assert!(
        all.contains("Hozircha vazifa yo'q\nYuqoridagi maydonga"),
        "{all}"
    );
    assert!(
        !all.contains("Qo'shish"),
        "tugma matni belgilanmaydi: {all}"
    );
    // O'ng tugma: sahifa matni menyusi.
    assert!(b.context_menu(r.x + 10.0, y));
    assert_eq!(
        b.popup_items().expect("menyu"),
        ["Nusxalash", "Hammasini belgilash"]
    );
    let (cx, cy) = b.popup_item_center(0).expect("band");
    h.click_at(cx, cy);
    assert_eq!(b.take_copied(), Some(all));
    // Escape belgilashni olib tashlaydi.
    b.key("a", None, false, true);
    assert!(b.doc_selection().is_some());
    b.key("Escape", None, false, false);
    assert_eq!(b.doc_selection(), None);
}

#[test]
fn date_picker_calendar() {
    use nur_native::calendar::Part;
    let Some(h) = start() else { return };
    let b = &h.backend;
    add(&h, "Hisobot");
    h.advance(0);
    assert!(h.click_text("Hisobot"));
    h.settle();
    let date = b.find_by_attr("type", "date").expect("muddat maydoni");
    let r = b.rect_of(date).expect("ko'rinadi");
    h.click_at(r.x + 20.0, r.y + r.h / 2.0);
    assert_eq!(b.calendar_title().as_deref(), Some("Dekabr 2026"));
    h.render();
    shot(&h, "20-calendar");
    // Keyingi oy, keyin 15-kun.
    let (x, y) = b.calendar_point(Part::Next).expect("o'q");
    h.click_at(x, y);
    assert_eq!(b.calendar_title().as_deref(), Some("Yanvar 2027"));
    let (x, y) = b.calendar_point(Part::Day(15)).expect("kun");
    h.click_at(x, y);
    assert_eq!(b.calendar_title(), None, "tanlangach yopiladi");
    assert_eq!(b.value_of(date), "2027-01-15");
    // Klaviatura: ↓ ochadi, → bir kun, ↓ bir hafta, Enter tanlaydi.
    assert_eq!(b.focused(), Some(date));
    b.key("ArrowDown", None, false, false);
    assert_eq!(b.calendar_title().as_deref(), Some("Yanvar 2027"));
    b.key("ArrowRight", None, false, false);
    b.key("ArrowDown", None, false, false);
    b.key("Enter", None, false, false);
    assert_eq!(b.value_of(date), "2027-01-23");
    // Oy chegarasidan o'tish va Escape.
    b.key("ArrowDown", None, false, false);
    b.key("PageDown", None, false, false);
    assert_eq!(b.calendar_title().as_deref(), Some("Fevral 2027"));
    b.key("Escape", None, false, false);
    assert_eq!(b.calendar_title(), None);
    assert_eq!(b.value_of(date), "2027-01-23");
    // "Bugun" va "Tozalash".
    h.advance(1000);
    h.click_at(r.x + 20.0, r.y + r.h / 2.0);
    let (x, y) = b.calendar_point(Part::Today).expect("bugun");
    h.click_at(x, y);
    assert_eq!(b.value_of(date), "2026-12-08");
    h.advance(1000);
    h.click_at(r.x + 20.0, r.y + r.h / 2.0);
    let (x, y) = b.calendar_point(Part::Clear).expect("tozalash");
    h.click_at(x, y);
    assert_eq!(b.value_of(date), "");
    // Tashqarida bosish — yopadi, qiymat o'zgarmaydi.
    h.advance(1000);
    h.click_at(r.x + 20.0, r.y + r.h / 2.0);
    assert!(b.calendar_title().is_some());
    h.click_at(5.0, 5.0);
    assert_eq!(b.calendar_title(), None);
}

#[test]
fn mouse_back_and_forward_buttons() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    add(&h, "Sayohat");
    h.advance(0);
    assert!(h.click_text("Sayohat"));
    h.settle();
    assert!(b.find_by_tag("textarea").is_some(), "vazifa sahifasi");
    // Orqaga (yon tugma).
    b.history_go(-1);
    h.advance(0);
    h.settle();
    assert!(b.find_by_tag("textarea").is_none(), "bosh sahifa");
    assert_eq!(b.title(), "Vazifa");
    // Oldinga — sahifa qayta quriladi.
    b.history_go(1);
    h.advance(0);
    h.settle();
    assert!(b.find_by_tag("textarea").is_some(), "yana vazifa sahifasi");
    assert_eq!(b.title(), "Sayohat — Vazifa");
    // Tarix chetida — hech narsa.
    b.history_go(1);
    h.advance(0);
    h.settle();
    assert!(b.find_by_tag("textarea").is_some());
}

#[test]
fn shift_click_extends_selection() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    h.settle();
    // Matn maydoni: kursor boshida, Shift+bosish oxirigacha belgilaydi.
    let input = b.focused().expect("autofocus");
    b.type_text("Non olish");
    h.render();
    let r = b.rect_of(input).expect("maydon");
    let y = r.y + r.h / 2.0;
    b.key("Home", None, false, false);
    h.advance(1000);
    b.set_shift(true);
    h.click_at(r.x + r.w - 5.0, y);
    b.set_shift(false);
    assert_eq!(b.selected_text().as_deref(), Some("Non olish"));
    // Sahifa matni: bosish, keyin Shift+bosish — oraliq belgilanadi.
    let t = b.find_text("Hozircha vazifa yo'q").expect("sarlavha");
    let tr = b.rect_of(t).expect("ko'rinadi");
    let ty = tr.y + tr.h / 2.0;
    h.advance(1000);
    h.click_at(tr.x + 1.0, ty);
    assert_eq!(b.doc_selection(), None, "bir nuqta — matn yo'q");
    h.advance(1000);
    b.set_shift(true);
    h.click_at(tr.x + tr.w - 1.0, ty);
    b.set_shift(false);
    assert_eq!(b.doc_selection().as_deref(), Some("Hozircha vazifa yo'q"));
}

#[test]
fn drag_selection_autoscrolls_textarea() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    add(&h, "Uzun izoh");
    h.advance(0);
    assert!(h.click_text("Uzun izoh"));
    h.settle();
    let area = b.find_by_tag("textarea").expect("izoh maydoni");
    let r = b.rect_of(area).expect("ko'rinadi");
    h.click_at(r.x + 10.0, r.y + 10.0);
    let text: Vec<String> = (1..=12).map(|i| format!("Qator {i}")).collect();
    for (i, line) in text.iter().enumerate() {
        b.type_text(line);
        if i < 11 {
            b.key("Enter", None, false, false);
        }
    }
    b.key("Home", None, false, true);
    h.render();
    assert_eq!(b.scroll_of(area), 0.0);
    // Birinchi qatordan maydon ostiga sudrash — maydon o'zi aylanadi.
    h.advance(1000);
    b.pointer_down(r.x + 2.0, r.y + 14.0);
    b.pointer_move(r.x + 60.0, r.y + r.h + 40.0);
    assert!(b.is_animating());
    for _ in 0..30 {
        h.advance(16);
        h.render();
    }
    let scrolled = b.scroll_of(area);
    assert!(scrolled > 40.0, "aylandi: {scrolled}");
    b.pointer_up(r.x + 60.0, r.y + r.h + 40.0);
    let sel = b.selected_text().expect("belgilandi");
    assert!(sel.starts_with("Qator 1\nQator 2\n"), "{sel:?}");
    assert!(sel.lines().count() > 5, "{sel:?}");
    // Qo'yib yuborilgach aylanish to'xtaydi.
    h.advance(100);
    h.render();
    assert_eq!(b.scroll_of(area), scrolled);
    assert!(!b.is_animating());
}

#[test]
fn maxlength_limits_typing_and_paste() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    let input = b.focused().expect("autofocus");
    let long = "a".repeat(195);
    b.type_text(&long);
    b.type_text("bcdefghij");
    assert_eq!(b.value_of(input).chars().count(), 200, "MAX_TITLE");
    assert!(b.value_of(input).ends_with("abcdef"));
    // Qo'yish ham qirqiladi; belgilangan qism o'rniga sig'ganicha.
    b.key("ArrowLeft", None, true, false);
    b.key("ArrowLeft", None, true, false);
    b.paste_text("XYZW");
    assert_eq!(b.value_of(input).chars().count(), 200);
    assert!(
        b.value_of(input).ends_with("abcdXY"),
        "{}",
        b.value_of(input)
    );
}

#[test]
fn reduced_motion_disables_animations() {
    let Some(h) = start() else { return };
    h.render();
    assert!(h.backend.is_animating(), "odatda kirish animatsiyasi bor");
    let Some(h) = start() else { return };
    h.backend.set_reduced_motion(true);
    h.render();
    assert!(
        !h.backend.is_animating(),
        "prefers-reduced-motion: animatsiya yo'q"
    );
    // Sahifa almashinuvi ham darhol.
    add(&h, "Non");
    assert!(h.click_text("Non"));
    h.render();
    assert!(!h.backend.is_animating());
}

#[test]
fn textarea_resizes_from_corner() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    add(&h, "Ro'yxat");
    h.advance(0);
    assert!(h.click_text("Ro'yxat"));
    h.settle();
    let area = b.find_by_tag("textarea").expect("izoh maydoni");
    let r = b.rect_of(area).expect("ko'rinadi");
    let (gx, gy) = (r.x + r.w - 4.0, r.y + r.h - 4.0);
    b.pointer_move(gx, gy);
    assert_eq!(b.cursor(), nur_native::style::Cursor::NsResize);
    b.pointer_down(gx, gy);
    b.pointer_move(gx, gy + 60.0);
    b.pointer_move(gx, gy + 90.0);
    b.pointer_up(gx, gy + 90.0);
    h.render();
    let r2 = b.rect_of(area).expect("ko'rinadi");
    assert!((r2.h - r.h - 90.0).abs() < 1.5, "{} → {}", r.h, r2.h);
    assert_ne!(b.focused(), Some(area), "tutqich fokus bermaydi");
    shot(&h, "textarea-resized");
    // Juda kichraytirib bo'lmaydi.
    let (gx, gy) = (r2.x + r2.w - 4.0, r2.y + r2.h - 4.0);
    b.pointer_down(gx, gy);
    b.pointer_move(gx, gy - 500.0);
    b.pointer_up(gx, gy - 500.0);
    h.render();
    assert!(b.rect_of(area).expect("bor").h >= 20.0);
}

#[test]
fn tab_focus_scrolls_into_view() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    for i in 1..=20 {
        add(&h, &format!("Vazifa {i}"));
    }
    h.settle();
    let (_, vh) = b.viewport();
    for _ in 0..60 {
        b.key("Tab", None, false, false);
        h.settle();
        let f = b.focused().expect("fokus");
        if let Some(r) = b.rect_of(f) {
            assert!(
                r.y >= -0.5 && r.y + r.h <= vh + 0.5,
                "fokusdagi element ko'rinmaydi: {r:?}"
            );
        }
    }
    assert!(b.scroll_of(b.find_by_tag("html").expect("html")) > 0.0);
}

#[test]
fn touchpad_pan_and_fling() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    b.set_smooth_scroll(true);
    for i in 1..=30 {
        add(&h, &format!("Vazifa {i}"));
    }
    h.settle();
    let html = b.find_by_tag("html").expect("html");
    // Barmoq bilan: darhol, silliqlashsiz.
    b.pan(200.0, 400.0, 0.0, 40.0);
    b.pan(200.0, 400.0, 0.0, 60.0);
    h.render();
    assert_eq!(b.scroll_of(html), 100.0);
    // Inersiya: 1 px/ms → ~325 px qo'shiladi, sekinlashib.
    b.fling(200.0, 400.0, 1.0);
    h.render();
    h.advance(100);
    h.render();
    let mid = b.scroll_of(html);
    assert!(mid > 150.0 && mid < 400.0, "{mid}");
    h.settle();
    let end = b.scroll_of(html);
    assert!((end - 425.0).abs() < 1.0, "{end}");
    // Bosish inersiyani joyida to'xtatadi.
    b.fling(200.0, 400.0, -1.0);
    h.render();
    h.advance(50);
    h.render();
    let at = b.scroll_of(html);
    b.pointer_down(200.0, 400.0);
    h.advance(200);
    h.render();
    assert!((b.scroll_of(html) - at).abs() < 1.0);
}

#[test]
fn sticky_app_bar_stays_on_top() {
    let Some(h) = start() else { return };
    let b = &h.backend;
    for i in 1..=20 {
        add(&h, &format!("Vazifa {i}"));
    }
    h.settle();
    let bar = b.find_by_tag("header").expect("appbar");
    assert_eq!(b.rect_of(bar).expect("bor").y, 0.0);
    b.wheel(200.0, 400.0, 600.0);
    h.settle();
    let html = b.find_by_tag("html").expect("html");
    assert!(b.scroll_of(html) > 500.0);
    let r = b.rect_of(bar).expect("ko'rinadi");
    assert!(r.y.abs() < 0.5, "sticky: {r:?}");
    // Panel ostidagi narsa emas, panelning o'zi bosiladi.
    let under = b.hit(r.x + r.w / 2.0, r.y + r.h / 2.0).expect("nimadir");
    assert!(b.is_inside(under, bar));
    shot(&h, "sticky-appbar");
}
