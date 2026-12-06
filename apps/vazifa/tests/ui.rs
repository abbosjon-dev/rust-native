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
    dom.by_class("nur-tile__text")
        .into_iter()
        .map(|n| dom.text(n))
        .collect()
}

fn button(dom: &MockBackend, label: &str) -> NodeId {
    dom.by_attr("aria-label", label)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("tugma topilmadi: {label}"))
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
    assert!(dom.html().contains("2 faol") && dom.html().contains("0 tayyor"));

    dom.toggle(dom.by_class("nur-checkbox")[0]);
    assert!(dom.html().contains("1 faol") && dom.html().contains("1 tayyor"));
    let bar = dom.by_class("nur-progress__bar")[0];
    assert_eq!(dom.style_of(bar, "width").as_deref(), Some("50.00%"));
    let first = dom.by_class("nur-text--strike");
    assert_eq!(first.len(), 1);

    dom.click(dom.by_text("Faol").unwrap());
    assert_eq!(titles(&dom), ["Kod yozish"]);
    dom.click(dom.by_text("Bajarilgan").unwrap());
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

#[test]
fn edit_via_double_tap_and_edit_button() {
    let dom = start();
    add(&dom, "Eski nom");

    dom.dblclick(dom.by_class("nur-tile")[0]);
    let edit = dom.by_class("nur-field__input")[1];
    assert_eq!(dom.focused(), Some(edit));
    dom.input(edit, "Yangi nom");
    dom.key(edit, "Enter");
    dom.blur(edit); // ikkinchi marta saqlamasligi kerak
    assert_eq!(titles(&dom), ["Yangi nom"]);

    // Escape — bekor qilish (tahrirlash tugmasi orqali)
    dom.click(button(&dom, "Tahrirlash"));
    let edit = dom.by_class("nur-field__input")[1];
    dom.input(edit, "keraksiz");
    dom.key(edit, "Escape");
    assert_eq!(titles(&dom), ["Yangi nom"]);

    // Blur — saqlash
    dom.click(button(&dom, "Tahrirlash"));
    let edit = dom.by_class("nur-field__input")[1];
    dom.input(edit, "Blur bilan");
    dom.blur(edit);
    assert_eq!(titles(&dom), ["Blur bilan"]);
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
    let clear = button(&dom, "Bajarilganlarni tozalash");
    assert_eq!(dom.prop(clear, "disabled").as_deref(), Some("true"));
    dom.toggle(dom.by_class("nur-checkbox")[0]);
    dom.toggle(dom.by_class("nur-checkbox")[2]);
    assert_eq!(dom.prop(clear, "disabled").as_deref(), Some("false"));

    dom.click(clear);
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
    let scaffold = dom.by_class("nur-scaffold")[0];
    assert_eq!(dom.attr(scaffold, "data-theme").as_deref(), Some("system"));
    let toggle = button(&dom, "Mavzuni almashtirish");
    dom.click(toggle);
    assert_eq!(dom.attr(scaffold, "data-theme").as_deref(), Some("light"));
    dom.click(toggle);
    assert_eq!(dom.attr(scaffold, "data-theme").as_deref(), Some("dark"));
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
    assert!(dom2.html().contains("1 tayyor"));
    let scaffold = dom2.by_class("nur-scaffold")[0];
    assert_eq!(dom2.attr(scaffold, "data-theme").as_deref(), Some("dark"));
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
        dom.dblclick(dom.by_class("nur-tile")[1]);
        dom.key(dom.by_class("nur-field__input")[1], "Escape");
        dom.click(button(&dom, "Bajarilganlarni tozalash"));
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
