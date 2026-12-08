//! Ilovani brauzersiz, xotiradagi DOM'da to'liq sinash.

use std::rc::Rc;

use nur::backend::{Backend, NodeId};
use nur::mock::MockBackend;

fn start() -> Rc<MockBackend> {
    let dom = MockBackend::install();
    nur::mount("#app", vazifa::app).expect("#app topildi");
    dom
}

fn composer(dom: &MockBackend) -> NodeId {
    dom.by_class("nur-field__input")[0]
}

fn add(dom: &MockBackend, title: &str) {
    let input = composer(dom);
    dom.input(input, title);
    dom.key(input, "Enter");
}

fn titles(dom: &MockBackend) -> Vec<String> {
    dom.by_class("nur-tile__title")
        .into_iter()
        .map(|n| dom.text(n))
        .collect()
}

fn button(dom: &MockBackend, label: &str) -> NodeId {
    dom.by_attr("aria-label", label)
        .into_iter()
        .find(|b| dom.is_visible(*b))
        .unwrap_or_else(|| panic!("tugma topilmadi: {label}"))
}

/// Filtr yorliqlaridagi sonlar: [Hammasi, Faol, Bajarilgan].
fn badges(dom: &MockBackend) -> Vec<String> {
    dom.by_class("nur-tab__badge")
        .into_iter()
        .filter(|b| dom.is_visible(*b))
        .map(|b| dom.text(b))
        .collect()
}

/// "Boshqa amallar" pastki panelidagi bandni bosadi.
fn action(dom: &MockBackend, title: &str) {
    dom.click(button(dom, "Boshqa amallar"));
    assert_eq!(dom.by_class("nur-sheet").len(), 1);
    dom.click(
        dom.by_text(title)
            .unwrap_or_else(|| panic!("amal topilmadi: {title}")),
    );
}

/// Chap menyudagi bandni bosadi.
fn menu(dom: &MockBackend, title: &str) {
    dom.click(button(dom, "Menyu"));
    assert_eq!(dom.by_class("nur-drawer").len(), 1);
    dom.click(
        dom.by_text(title)
            .unwrap_or_else(|| panic!("menyu bandi topilmadi: {title}")),
    );
}

fn snackbar(dom: &MockBackend) -> Option<String> {
    dom.by_class("nur-snackbar__text")
        .first()
        .map(|n| dom.text(*n))
}

#[test]
fn empty_state_and_autofocus() {
    let dom = start();
    assert!(dom.html().contains("Hozircha vazifa yo'q"));
    assert_eq!(dom.focused(), Some(composer(&dom)));
    assert!(dom.stylesheets()[0].contains("--nur-primary"));
}

#[test]
fn add_toggle_filter_and_progress() {
    let dom = start();
    add(&dom, "  Non olish  ");
    add(&dom, "Kod yozish");
    assert_eq!(titles(&dom), ["Non olish", "Kod yozish"]);
    assert_eq!(dom.prop(composer(&dom), "value").as_deref(), Some(""));
    assert_eq!(badges(&dom), ["2", "2", "0"]);

    dom.toggle(dom.by_class("nur-checkbox")[0]);
    assert_eq!(badges(&dom), ["2", "1", "1"]);
    assert!(dom.html().contains("50%"));
    let tab = dom.by_class("nur-tab")[1];
    assert_eq!(dom.attr(tab, "aria-selected").as_deref(), Some("false"));
    let bar = dom.by_class("nur-progress__bar")[0];
    assert_eq!(dom.style_of(bar, "width").as_deref(), Some("50.00%"));
    let first = dom.by_class("nur-text--strike");
    assert_eq!(first.len(), 1);

    dom.click(dom.by_text("Faol").unwrap());
    assert_eq!(titles(&dom), ["Kod yozish"]);
    assert_eq!(dom.attr(tab, "aria-selected").as_deref(), Some("true"));
    // Klaviatura: → keyingi yorliq.
    dom.key(tab, "ArrowRight");
    assert_eq!(titles(&dom), ["Non olish"]);
    dom.toggle(dom.by_class("nur-checkbox")[0]);
    assert!(titles(&dom).is_empty());
    assert!(dom.html().contains("Hali bajarilgan vazifa yo'q"));
    dom.click(dom.by_text("Hammasi").unwrap());
    assert_eq!(titles(&dom).len(), 2);
}

#[test]
fn validation_error_shows_under_field_and_clears() {
    let dom = start();
    add(&dom, "   ");
    let error = dom.by_class("nur-field__error");
    assert_eq!(dom.text(error[0]), "Vazifa nomini yozing");
    assert!(
        dom.attr(dom.by_class("nur-field")[0], "class")
            .unwrap()
            .contains("has-error")
    );
    dom.input(composer(&dom), "a");
    assert!(dom.by_class("nur-field__error").is_empty());
}

#[test]
fn add_button_works_like_enter() {
    let dom = start();
    dom.input(composer(&dom), "Tugma orqali");
    dom.click(dom.by_text("Qo'shish").unwrap());
    assert_eq!(titles(&dom), ["Tugma orqali"]);
}

/// Ko'rinib turgan sahifaning sarlavhasi.
fn page_title(dom: &MockBackend) -> String {
    dom.by_class("nur-appbar__title")
        .into_iter()
        .find(|t| dom.is_visible(*t))
        .map(|t| dom.text(t))
        .unwrap_or_default()
}

fn open_task(dom: &MockBackend, title: &str) {
    dom.click(dom.by_text(title).expect("vazifa ro'yxatda"));
    assert_eq!(page_title(dom), "Vazifa");
}

/// Vazifa sahifasidagi nom maydoni.
fn editor(dom: &MockBackend) -> NodeId {
    dom.by_class("nur-field__input")
        .into_iter()
        .find(|n| dom.is_visible(*n))
        .unwrap()
}

#[test]
fn task_page_rename_toggle_and_back() {
    let dom = start();
    add(&dom, "Eski nom");
    open_task(&dom, "Eski nom");
    assert_eq!(dom.url(), "#/vazifa/0");
    let field = editor(&dom);
    assert_eq!(dom.prop(field, "value").as_deref(), Some("Eski nom"));

    // Enter — saqlash.
    dom.input(field, "Yangi nom");
    dom.key(field, "Enter");
    assert_eq!(snackbar(&dom).as_deref(), Some("Saqlandi"));
    assert_eq!(titles(&dom), ["Yangi nom"]);

    // Escape — bekor qilish, blur bilan saqlanmaydi.
    dom.input(field, "keraksiz");
    dom.key(field, "Escape");
    dom.blur(field);
    assert_eq!(titles(&dom), ["Yangi nom"]);
    assert_eq!(dom.prop(field, "value").as_deref(), Some("Yangi nom"));

    // Bo'sh nom — xato, saqlanmaydi.
    dom.input(field, "  ");
    dom.blur(field);
    assert_eq!(
        dom.text(dom.by_class("nur-field__error")[0]),
        "Vazifa nomini yozing"
    );
    assert_eq!(titles(&dom), ["Yangi nom"]);

    // Switch bosh sahifadagi checkbox bilan bir xil holatni boshqaradi.
    dom.toggle(dom.by_class("nur-switch")[0]);
    assert!(dom.html().contains("Vazifa bajarilgan"));
    assert!(dom.html().contains("100%"));

    // AppBar'dagi avtomatik "Orqaga" tugmasi.
    dom.click(button(&dom, "Orqaga"));
    dom.advance(0);
    assert_eq!(page_title(&dom), "Vazifa");
    assert!(dom.is_visible(composer(&dom)), "bosh sahifa qaytdi");
    assert_eq!(dom.url(), "");
}

#[test]
fn checkbox_and_delete_in_tile_do_not_open_page() {
    let dom = start();
    add(&dom, "a");
    dom.click(dom.by_class("nur-checkbox")[0]);
    dom.click(button(&dom, "O'chirish"));
    assert!(dom.is_visible(composer(&dom)));
    assert_eq!(dom.by_class("nur-page").len(), 1);
}

#[test]
fn delete_from_task_page_asks_for_confirmation() {
    let dom = start();
    add(&dom, "a");
    add(&dom, "b");
    open_task(&dom, "b");

    dom.click(button(&dom, "Vazifani o'chirish"));
    assert!(dom.html().contains("«b» ro'yxatdan olib tashlanadi."));
    dom.click(dom.by_text("Bekor qilish").unwrap());
    assert!(dom.by_class("nur-dialog").is_empty());
    assert_eq!(titles(&dom), ["a", "b"]);

    dom.click(button(&dom, "Vazifani o'chirish"));
    dom.click(dom.by_text("O'chirish").unwrap());
    dom.advance(0);
    assert!(dom.by_class("nur-dialog").is_empty());
    assert!(dom.is_visible(composer(&dom)), "bosh sahifaga qaytdi");
    assert_eq!(titles(&dom), ["a"]);
    assert_eq!(snackbar(&dom).as_deref(), Some("«b» o'chirildi"));
    dom.click(dom.by_text("Qaytarish").unwrap());
    assert_eq!(titles(&dom), ["a", "b"]);
}

#[test]
fn deep_link_to_task_and_missing_task() {
    let dom = MockBackend::install();
    dom.storage_set("vazifa", "vazifa/1\n3\t0\tHavola orqali");
    dom.visit("#/vazifa/3");
    nur::mount("#app", vazifa::app);
    assert_eq!(page_title(&dom), "Vazifa");
    assert_eq!(
        dom.prop(editor(&dom), "value").as_deref(),
        Some("Havola orqali")
    );

    dom.visit("#/vazifa/99");
    assert!(dom.html().contains("Vazifa topilmadi"));
    dom.click(dom.by_text("Bosh sahifaga").unwrap());
    dom.advance(0);
    assert!(dom.is_visible(composer(&dom)));
    assert_eq!(dom.by_class("nur-page").len(), 1);
}

#[test]
fn about_dialog() {
    let dom = start();
    menu(&dom, "Ilova haqida");
    assert!(dom.by_class("nur-drawer").is_empty(), "menyu yopiladi");
    assert!(dom.html().contains("Vazifa haqida"));
    dom.click(dom.by_text("Yopish").unwrap());
    assert!(dom.by_class("nur-dialog").is_empty());
}

#[test]
fn delete_shows_snackbar_and_undo_restores_position() {
    let dom = start();
    add(&dom, "a");
    add(&dom, "b");
    add(&dom, "c");

    dom.click(dom.by_attr("aria-label", "O'chirish")[1]);
    assert_eq!(titles(&dom), ["a", "c"]);
    assert_eq!(snackbar(&dom).as_deref(), Some("«b» o'chirildi"));

    dom.click(dom.by_text("Qaytarish").unwrap());
    assert_eq!(titles(&dom), ["a", "b", "c"]);
    assert_eq!(snackbar(&dom), None);

    dom.click(dom.by_attr("aria-label", "O'chirish")[0]);
    dom.advance(4000);
    assert_eq!(snackbar(&dom), None, "xabar o'zi yo'qoladi");
    assert_eq!(titles(&dom), ["b", "c"]);
}

#[test]
fn clear_done_with_undo() {
    let dom = start();
    for t in ["a", "b", "c"] {
        add(&dom, t);
    }
    dom.click(button(&dom, "Boshqa amallar"));
    assert!(
        dom.by_text("Bajarilganlarni tozalash").is_none(),
        "bajarilgan yo'q — band yo'q"
    );
    dom.key(dom.by_class("nur-sheet")[0], "Escape");
    dom.toggle(dom.by_class("nur-checkbox")[0]);
    dom.toggle(dom.by_class("nur-checkbox")[2]);

    action(&dom, "Bajarilganlarni tozalash");
    assert!(dom.by_class("nur-sheet").is_empty());
    assert_eq!(titles(&dom), ["b"]);
    assert_eq!(
        snackbar(&dom).as_deref(),
        Some("2 ta bajarilgan vazifa tozalandi")
    );
    dom.click(dom.by_text("Qaytarish").unwrap());
    assert_eq!(titles(&dom), ["a", "b", "c"]);
}

#[test]
fn theme_toggle_cycles_and_persists() {
    let dom = start();
    let root = dom.by_class("nur-root")[0];
    assert_eq!(dom.attr(root, "data-theme").as_deref(), Some("system"));
    let toggle = button(&dom, "Mavzuni almashtirish");
    dom.click(toggle);
    assert_eq!(dom.attr(root, "data-theme").as_deref(), Some("light"));
    dom.click(toggle);
    assert_eq!(dom.attr(root, "data-theme").as_deref(), Some("dark"));
    assert_eq!(dom.storage_get("vazifa.theme").as_deref(), Some("dark"));
}

#[test]
fn persists_to_storage_and_restores() {
    let dom = start();
    add(&dom, "Saqlanadi");
    dom.toggle(dom.by_class("nur-checkbox")[0]);
    let saved = dom.storage_get("vazifa").unwrap();

    let dom2 = MockBackend::install();
    dom2.storage_set("vazifa", &saved);
    dom2.storage_set("vazifa.theme", "dark");
    nur::mount("#app", vazifa::app);
    assert_eq!(titles(&dom2), ["Saqlanadi"]);
    assert_eq!(badges(&dom2), ["1", "0", "1"]);
    let root = dom2.by_class("nur-root")[0];
    assert_eq!(dom2.attr(root, "data-theme").as_deref(), Some("dark"));
}

#[test]
fn no_leaks_after_many_operations() {
    let dom = start();
    add(&dom, "boshlang'ich");
    let base_nodes = dom.live_nodes();
    let base_handlers = nur::events::live();
    let base_reactive = nur::reactive::stats();

    for i in 0..30 {
        add(&dom, &format!("vazifa {i}"));
        dom.toggle(dom.by_class("nur-checkbox")[1]);
        dom.click(dom.by_text("Faol").unwrap());
        dom.click(dom.by_text("Hammasi").unwrap());
        dom.click(dom.by_class("nur-tile")[1]);
        dom.click(button(&dom, "Vazifani o'chirish"));
        dom.key(dom.by_class("nur-dialog")[0], "Escape");
        dom.back();
        action(&dom, "Bajarilganlarni tozalash");
        menu(&dom, "Statistika");
        dom.click(dom.by_text("Umumiy").unwrap());
        dom.back();
        dom.advance(5000);
    }
    assert_eq!(titles(&dom), ["boshlang'ich"]);
    assert_eq!(
        dom.live_nodes(),
        base_nodes,
        "DOM tugunlari oqmasligi kerak"
    );
    assert_eq!(
        nur::events::live(),
        base_handlers,
        "ishlovchilar oqmasligi kerak"
    );
    assert_eq!(
        nur::reactive::stats(),
        base_reactive,
        "signal/effektlar oqmasligi kerak"
    );
}

#[test]
fn actions_sheet_toggles_all() {
    let dom = start();
    action(&dom, "Vazifa qo'shilgach, bu yerda amallar paydo bo'ladi");
    dom.click(dom.by_class("nur-dialog-barrier")[0]);
    assert!(dom.by_class("nur-sheet").is_empty());

    add(&dom, "a");
    add(&dom, "b");
    action(&dom, "Hammasini bajarilgan deb belgilash");
    assert_eq!(badges(&dom), ["2", "0", "2"]);
    action(&dom, "Hammasini faol qilish");
    assert_eq!(badges(&dom), ["2", "2", "0"]);
}

#[test]
fn drawer_navigates_to_stats_and_tabs_work() {
    let dom = start();
    for t in ["a", "b", "c"] {
        add(&dom, t);
    }
    dom.toggle(dom.by_class("nur-checkbox")[1]);

    // Bosh sahifada menyuda "Vazifalar" tanlangan.
    dom.click(button(&dom, "Menyu"));
    let selected = dom.by_class("nur-tile--selected");
    assert_eq!(selected.len(), 1);
    assert_eq!(dom.text(selected[0]), "Vazifalar");
    dom.key(dom.by_class("nur-drawer")[0], "Escape");

    menu(&dom, "Statistika");
    assert_eq!(page_title(&dom), "Statistika");
    assert_eq!(dom.url(), "#/statistika");
    assert!(dom.html().contains("33%"));
    assert!(dom.html().contains("Yana 2 ta vazifa qoldi"));

    // Yorliqlar: faqat tanlangan panel ko'rinadi.
    let panels = dom.by_class("nur-tab-panel");
    let visible = |dom: &MockBackend| panels.iter().filter(|p| dom.is_visible(**p)).count();
    assert_eq!(visible(&dom), 1);
    dom.click(dom.by_text("Bajarilgan (1)").unwrap());
    assert!(dom.is_visible(panels[2]) && !dom.is_visible(panels[0]));
    let tabs: Vec<_> = dom
        .by_class("nur-tab")
        .into_iter()
        .filter(|t| dom.is_visible(*t))
        .collect();
    dom.key(tabs[2], "Home");
    assert!(dom.is_visible(panels[0]));
    assert_eq!(dom.focused(), Some(tabs[0]), "fokus yangi yorliqqa o'tadi");
    dom.key(tabs[0], "ArrowLeft");
    assert!(dom.is_visible(panels[2]), "chapga — oxirgisiga aylanadi");

    // Ro'yxatdan vazifa sahifasiga o'tish.
    dom.click(dom.by_text("Faol (2)").unwrap());
    let a = dom
        .by_text("a")
        .into_iter()
        .find(|n| dom.is_visible(*n))
        .unwrap();
    dom.click(a);
    assert_eq!(page_title(&dom), "Vazifa");
    assert_eq!(dom.url(), "#/vazifa/0");

    // Ichki sahifalarda menyu o'rniga "Orqaga" tugmasi.
    dom.back();
    assert_eq!(page_title(&dom), "Statistika");
    assert!(
        dom.by_attr("aria-label", "Menyu")
            .iter()
            .all(|m| !dom.is_visible(*m))
    );
    dom.click(button(&dom, "Orqaga"));
    dom.advance(0);
    assert!(dom.is_visible(composer(&dom)));
    assert_eq!(dom.by_class("nur-page").len(), 1);
    // Bosh sahifada "Vazifalar" bandi faqat menyuni yopadi.
    menu(&dom, "Vazifalar");
    assert!(dom.by_class("nur-drawer").is_empty());
    assert_eq!(dom.by_class("nur-page").len(), 1);
}

#[test]
fn priority_and_due_date() {
    let dom = start();
    dom.set_today("2026-12-07");
    add(&dom, "Hisobot");
    assert!(
        dom.by_class("nur-chip").is_empty(),
        "oddiy vazifada belgi yo'q"
    );

    open_task(&dom, "Hisobot");
    let select = dom.by_tag("select")[0];
    dom.change(select, "0"); // Yuqori
    let date = dom
        .by_attr("type", "date")
        .into_iter()
        .find(|n| dom.is_visible(*n))
        .unwrap();
    dom.input(date, "2026-12-05");
    let saved = dom.storage_get("vazifa").unwrap();
    assert!(saved.contains("\th\t-\t2026-12-05\tHisobot"), "{saved}");

    dom.back();
    dom.advance(0);
    let chips: Vec<String> = dom
        .by_class("nur-chip")
        .into_iter()
        .filter(|c| dom.is_visible(*c))
        .map(|c| dom.text(c))
        .collect();
    assert_eq!(chips, ["Muhim", "2 kun kechikdi"]);

    menu(&dom, "Statistika");
    assert!(dom.html().contains("1 ta vazifaning muddati o'tgan"));

    // Bajarilgan vazifa kechikkan hisoblanmaydi va sana oddiy ko'rinadi.
    dom.back();
    dom.advance(0);
    dom.toggle(dom.by_class("nur-checkbox")[0]);
    assert!(dom.html().contains("5-dekabr"));
}

#[test]
fn sort_from_actions_sheet_is_saved() {
    let dom = start();
    add(&dom, "Oddiy");
    add(&dom, "Shoshilinch");
    open_task(&dom, "Shoshilinch");
    dom.change(dom.by_tag("select")[0], "0"); // Yuqori
    dom.back();
    dom.advance(0);
    assert_eq!(titles(&dom), ["Oddiy", "Shoshilinch"]);

    action(&dom, "Muhimlik bo'yicha");
    assert_eq!(titles(&dom), ["Shoshilinch", "Oddiy"]);
    assert!(dom.by_class("nur-sheet").is_empty(), "panel yopiladi");
    assert_eq!(dom.storage_get("vazifa.sort").as_deref(), Some("priority"));
    assert!(dom.html().contains("Muhimlik bo'yicha"), "sarlavhada belgi");

    action(&dom, "Qo'shilgan tartibda");
    assert_eq!(titles(&dom), ["Oddiy", "Shoshilinch"]);
}

#[test]
fn search_filters_list_counts_and_clears() {
    let dom = start();
    add(&dom, "Non olish");
    add(&dom, "Kod yozish");
    add(&dom, "Nonvoyxonaga borish");
    let search = dom.by_attr("type", "search")[0];
    assert!(button_opt(&dom, "Tozalash").is_none());

    dom.input(search, "NON");
    assert_eq!(titles(&dom), ["Non olish", "Nonvoyxonaga borish"]);
    assert_eq!(badges(&dom), ["2", "2", "0"]);

    dom.input(search, "yo'q narsa");
    assert!(titles(&dom).is_empty());
    assert!(
        dom.html()
            .contains("«yo'q narsa» bo'yicha hech narsa topilmadi")
    );

    dom.click(button(&dom, "Tozalash"));
    assert_eq!(titles(&dom).len(), 3);
    assert_eq!(dom.prop(search, "value").as_deref(), Some(""));
    assert_eq!(dom.focused(), Some(search), "fokus maydonga qaytadi");

    dom.input(search, "kod");
    dom.key(search, "Escape");
    assert_eq!(titles(&dom).len(), 3);
}

fn button_opt(dom: &MockBackend, label: &str) -> Option<NodeId> {
    dom.by_attr("aria-label", label)
        .into_iter()
        .find(|b| dom.is_visible(*b))
}

#[test]
fn export_then_import_with_undo() {
    let dom = start();
    dom.set_today("2026-12-07");
    add(&dom, "Non olish");
    add(&dom, "Kod yozish");

    action(&dom, "Faylga saqlash");
    let files = dom.saved_files();
    assert_eq!(files.len(), 1);
    let (name, data) = files[0].clone();
    assert_eq!(name, "vazifalar-2026-12-07.txt");
    assert_eq!(
        snackbar(&dom).as_deref(),
        Some("2 ta vazifa faylga saqlandi")
    );

    let picker = || {
        dom.click(button(&dom, "Boshqa amallar"));
        dom.by_attr("type", "file")[0]
    };

    // Takroriy import: hech narsa qo'shilmaydi.
    dom.pick_file(picker(), &name, &data);
    assert!(dom.by_class("nur-sheet").is_empty());
    assert_eq!(titles(&dom), ["Non olish", "Kod yozish"]);

    // Boshqa fayldan: yangilari qo'shiladi, "Qaytarish" bilan bekor qilinadi.
    let other = "vazifa/2\n0\t0\th\t2026-12-10\tYangi vazifa\n1\t0\tn\t\tNon olish";
    dom.pick_file(picker(), "boshqa.txt", other);
    assert_eq!(titles(&dom), ["Non olish", "Kod yozish", "Yangi vazifa"]);
    assert_eq!(snackbar(&dom).as_deref(), Some("1 ta vazifa qo'shildi"));
    dom.click(dom.by_text("Qaytarish").unwrap());
    assert_eq!(titles(&dom), ["Non olish", "Kod yozish"]);

    // Noto'g'ri fayl.
    dom.pick_file(picker(), "rasm.png", "PNG...");
    assert_eq!(
        snackbar(&dom).as_deref(),
        Some("«rasm.png» — Vazifa fayli emas")
    );
    assert_eq!(titles(&dom).len(), 2);
}

#[test]
fn steps_inside_task() {
    let dom = start();
    add(&dom, "Sayohat");
    open_task(&dom, "Sayohat");
    let step_field = || {
        dom.by_attr("placeholder", "Yangi qadam qo'shish")
            .into_iter()
            .find(|n| dom.is_visible(*n))
            .unwrap()
    };
    for title in ["Chipta olish", "Sumka yig'ish", "  "] {
        dom.input(step_field(), title);
        dom.key(step_field(), "Enter");
    }
    assert!(
        dom.html().contains("Vazifa nomini yozing"),
        "bo'sh qadam — xato"
    );
    assert_eq!(dom.prop(step_field(), "value").as_deref(), Some("  "));
    let step_titles = |dom: &MockBackend| -> Vec<String> {
        dom.by_class("nur-tile__title")
            .into_iter()
            .filter(|n| dom.is_visible(*n))
            .map(|n| dom.text(n))
            .collect()
    };
    assert_eq!(step_titles(&dom), ["Chipta olish", "Sumka yig'ish"]);

    let boxes: Vec<_> = dom
        .by_attr("aria-label", "Qadam bajarildi")
        .into_iter()
        .filter(|n| dom.is_visible(*n))
        .collect();
    dom.toggle(boxes[0]);
    assert!(dom.html().contains("1/2"));
    dom.click(button(&dom, "Qadamni o'chirish"));
    assert_eq!(step_titles(&dom), ["Sumka yig'ish"]);

    assert!(
        dom.storage_get("vazifa")
            .unwrap()
            .ends_with("Sayohat\n-\t0\tSumka yig'ish")
    );

    dom.back();
    dom.advance(0);
    let chips: Vec<String> = dom
        .by_class("nur-chip")
        .into_iter()
        .filter(|c| dom.is_visible(*c))
        .map(|c| dom.text(c))
        .collect();
    assert_eq!(chips, ["0/1"]);
}

#[test]
fn recurring_task_moves_to_next_date() {
    let dom = start();
    dom.set_today("2026-12-07");
    add(&dom, "Sport");
    open_task(&dom, "Sport");
    let selects: Vec<_> = dom
        .by_tag("select")
        .into_iter()
        .filter(|n| dom.is_visible(*n))
        .collect();
    dom.change(selects[1], "2"); // Har hafta
    let switch = dom
        .by_attr("role", "switch")
        .into_iter()
        .find(|n| dom.is_visible(*n))
        .unwrap();

    dom.toggle(switch);
    assert_eq!(
        snackbar(&dom).as_deref(),
        Some("Bajarildi. Keyingi muddat: 14-dekabr")
    );
    assert_eq!(
        dom.prop(switch, "checked").as_deref(),
        Some("false"),
        "kalit qaytadi: vazifa hali ochiq"
    );
    let date = dom
        .by_attr("type", "date")
        .into_iter()
        .find(|n| dom.is_visible(*n))
        .unwrap();
    assert_eq!(dom.prop(date, "value").as_deref(), Some("2026-12-14"));

    // "Qaytarish" — muddat yana bo'sh.
    dom.click(dom.by_text("Qaytarish").unwrap());
    assert_eq!(dom.prop(date, "value").as_deref(), Some(""));

    // Ro'yxatda takrorlanish belgisi.
    dom.back();
    dom.advance(0);
    let chips: Vec<String> = dom
        .by_class("nur-chip")
        .into_iter()
        .filter(|c| dom.is_visible(*c))
        .map(|c| dom.text(c))
        .collect();
    assert_eq!(chips, ["Har hafta"]);

    // Ro'yxatdagi checkbox ham shunday ishlaydi.
    dom.toggle(dom.by_class("nur-checkbox")[0]);
    assert_eq!(
        dom.prop(dom.by_class("nur-checkbox")[0], "checked")
            .as_deref(),
        Some("false")
    );
    assert!(dom.html().contains("14-dekabr"));
}

#[test]
fn steps_can_be_reordered() {
    let dom = start();
    add(&dom, "Sayohat");
    open_task(&dom, "Sayohat");
    let field = dom
        .by_attr("placeholder", "Yangi qadam qo'shish")
        .into_iter()
        .find(|n| dom.is_visible(*n))
        .unwrap();
    for title in ["Bir", "Ikki", "Uch"] {
        dom.input(field, title);
        dom.key(field, "Enter");
    }
    let handles = dom.by_attr("aria-label", "Qadamni ko'chirish");
    assert_eq!(handles.len(), 3);
    dom.drag(handles[0], "0", &["1", "2"]);
    let saved = dom.storage_get("vazifa").unwrap();
    assert!(
        saved.ends_with("-\t0\tIkki\n-\t0\tUch\n-\t0\tBir"),
        "{saved}"
    );
    dom.key(handles[0], "Home");
    assert!(
        dom.storage_get("vazifa")
            .unwrap()
            .ends_with("-\t0\tBir\n-\t0\tIkki\n-\t0\tUch")
    );
}

#[test]
fn main_list_reorder_only_when_unfiltered() {
    let dom = start();
    for title in ["Bir", "Ikki", "Uch"] {
        add(&dom, title);
    }
    let handles = || dom.by_attr("aria-label", "Vazifani ko'chirish");
    let enabled = || {
        handles()
            .iter()
            .filter(|h| dom.prop(**h, "disabled").as_deref() != Some("true"))
            .count()
    };
    assert_eq!(enabled(), 3);
    dom.drag(handles()[2], "2", &["1", "0"]);
    assert_eq!(titles(&dom), ["Uch", "Bir", "Ikki"]);
    assert!(
        dom.storage_get("vazifa")
            .unwrap()
            .contains("2\t0\t\tn\t-\t\tUch\n0\t0")
    );

    // Qidiruvda dastaklar o'chadi va sudrash ishlamaydi.
    let search = dom.by_attr("type", "search")[0];
    dom.input(search, "i");
    assert_eq!(enabled(), 0);
    dom.drag(handles()[0], "2", &["1"]);
    dom.input(search, "");
    assert_eq!(titles(&dom), ["Uch", "Bir", "Ikki"]);

    // Saralangan ro'yxatda ham.
    action(&dom, "Muddat bo'yicha");
    assert_eq!(enabled(), 0);
    action(&dom, "Qo'shilgan tartibda");
    assert_eq!(enabled(), 3);
}

#[test]
fn weekly_chart_counts_completions_per_day() {
    let dom = start();
    for t in ["a", "b", "c"] {
        add(&dom, t);
    }
    dom.set_today("2026-12-06");
    dom.toggle(dom.by_class("nur-checkbox")[0]);
    dom.set_today("2026-12-08");
    dom.toggle(dom.by_class("nur-checkbox")[1]);
    dom.toggle(dom.by_class("nur-checkbox")[2]);

    menu(&dom, "Statistika");
    let cols = dom.by_class("nur-chart__col");
    assert_eq!(cols.len(), 7);
    let labels: Vec<String> = dom
        .by_class("nur-chart__label")
        .into_iter()
        .map(|n| dom.text(n))
        .collect();
    assert_eq!(labels, ["Ch", "Pa", "Ju", "Sh", "Ya", "Du", "Se"]);
    assert_eq!(
        dom.attr(cols[6], "aria-label").as_deref(),
        Some("8-dekabr, seshanba: 2 ta")
    );
    assert_eq!(
        dom.attr(cols[4], "aria-label").as_deref(),
        Some("6-dekabr, yakshanba: 1 ta")
    );
    // Raqam faqat bugungi (va eng katta) ustun ustida.
    let values: Vec<String> = dom
        .by_class("nur-chart__value")
        .into_iter()
        .map(|n| dom.text(n))
        .collect();
    assert_eq!(values, ["2 ta"]);
    assert!(dom.html().contains("3 ta bajarildi"));
    assert!(dom.html().contains("Eng faol kun — seshanba"));

    // Jadval ko'rinishi.
    dom.click(dom.by_text("Jadval").unwrap());
    assert!(dom.by_class("nur-chart__col").is_empty());
    assert_eq!(dom.by_tag("tr").len(), 7);

    // Bekor qilish tarixdan ham ayiradi.
    dom.back();
    dom.advance(0);
    dom.toggle(dom.by_class("nur-checkbox")[2]);
    menu(&dom, "Statistika");
    assert!(dom.html().contains("2 ta bajarildi"));
}

#[test]
fn document_title_follows_page() {
    let dom = start();
    assert_eq!(dom.title(), "Vazifa");
    add(&dom, "Non olish");
    open_task(&dom, "Non olish");
    assert_eq!(dom.title(), "Non olish — Vazifa");
    // Nom saqlanganda sarlavha ham yangilanadi.
    let field = editor(&dom);
    dom.input(field, "Sut olish");
    dom.key(field, "Enter");
    assert_eq!(dom.title(), "Sut olish — Vazifa");
    dom.click(button(&dom, "Orqaga"));
    dom.advance(0);
    assert_eq!(dom.title(), "Vazifa");
    menu(&dom, "Statistika");
    dom.advance(0);
    assert_eq!(dom.title(), "Statistika — Vazifa");
    dom.back();
    dom.advance(0);
    assert_eq!(dom.title(), "Vazifa");
}
