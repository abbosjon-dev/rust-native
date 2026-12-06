//! Ilovani brauzersiz, xotiradagi DOM'da to'liq sinash.

use std::rc::Rc;

use nur::backend::Backend;
use nur::mock::MockBackend;

fn start() -> Rc<MockBackend> {
    let dom = MockBackend::install();
    nur::mount("#app", vazifa::app).expect("#app topildi");
    dom
}

fn new_input(dom: &MockBackend) -> nur::backend::NodeId {
    dom.by_class("nur-input")[0]
}

fn add(dom: &MockBackend, title: &str) {
    let input = new_input(dom);
    dom.input(input, title);
    dom.key(input, "Enter");
}

fn titles(dom: &MockBackend) -> Vec<String> {
    dom.by_tag("li")
        .into_iter()
        .map(|li| dom.text(li).replace('×', "").trim().to_owned())
        .filter(|t| !t.is_empty() && t != "Bu bo'limda vazifa yo'q")
        .collect()
}

#[test]
fn shows_empty_state_and_focuses_input() {
    let dom = start();
    assert!(dom.html().contains("Hozircha vazifa yo'q"));
    assert_eq!(dom.focused(), Some(new_input(&dom)));
    assert!(dom.stylesheets()[0].contains("--nur-accent"));
}

#[test]
fn add_toggle_filter_clear() {
    let dom = start();
    add(&dom, "  Non olish  ");
    add(&dom, "Kod yozish");
    assert_eq!(titles(&dom), ["Non olish", "Kod yozish"]);
    assert_eq!(
        dom.prop(new_input(&dom), "value").as_deref(),
        Some(""),
        "maydon tozalandi"
    );
    assert!(dom.html().contains("2 ta faol"));

    let first_check = dom.by_class("nur-check")[0];
    dom.toggle(first_check);
    assert!(dom.html().contains("1 ta faol"));
    assert!(dom.html().contains("Tozalash (1)"));

    dom.click(dom.by_text("Faol").unwrap());
    assert_eq!(titles(&dom), ["Kod yozish"]);
    dom.click(dom.by_text("Bajarilgan").unwrap());
    assert_eq!(titles(&dom), ["Non olish"]);
    dom.click(dom.by_text("Hammasi").unwrap());

    dom.click(dom.by_text("Tozalash (1)").unwrap());
    assert_eq!(titles(&dom), ["Kod yozish"]);
}

#[test]
fn empty_title_shows_error_and_typing_clears_it() {
    let dom = start();
    add(&dom, "   ");
    assert_eq!(dom.by_class("nur-alert").len(), 1);
    assert!(dom.html().contains("Vazifa nomini yozing"));
    dom.input(new_input(&dom), "a");
    assert!(dom.by_class("nur-alert").is_empty());
}

#[test]
fn edit_with_double_click() {
    let dom = start();
    add(&dom, "Eski nom");
    dom.dblclick(dom.by_text("Eski nom").unwrap());

    let edit = dom.by_class("nur-input")[1];
    assert_eq!(dom.focused(), Some(edit));
    dom.input(edit, "Yangi nom");
    dom.key(edit, "Enter");
    dom.blur(edit); // ikkinchi marta saqlamasligi kerak
    assert_eq!(titles(&dom), ["Yangi nom"]);

    // Escape — bekor qilish
    dom.dblclick(dom.by_text("Yangi nom").unwrap());
    let edit = dom.by_class("nur-input")[1];
    dom.input(edit, "keraksiz");
    dom.key(edit, "Escape");
    assert_eq!(titles(&dom), ["Yangi nom"]);

    // Bo'sh nom — o'chirish
    dom.dblclick(dom.by_text("Yangi nom").unwrap());
    let edit = dom.by_class("nur-input")[1];
    dom.input(edit, "");
    dom.key(edit, "Enter");
    assert!(dom.html().contains("Hozircha vazifa yo'q"));
}

#[test]
fn toggle_all_and_delete() {
    let dom = start();
    add(&dom, "a");
    add(&dom, "b");
    dom.click(dom.by_text("✓").unwrap());
    assert!(dom.html().contains("0 ta faol"));
    let delete = dom.by_text("×").unwrap();
    dom.click(delete);
    assert_eq!(titles(&dom).len(), 1);
}

#[test]
fn persists_to_storage_and_restores() {
    let dom = start();
    add(&dom, "Saqlanadi");
    dom.toggle(dom.by_class("nur-check")[0]);
    let saved = dom.storage_get("vazifa").unwrap();
    assert!(saved.contains("Saqlanadi"));

    // Yangi "sahifa" — shu ma'lumot bilan
    let dom2 = MockBackend::install();
    dom2.storage_set("vazifa", &saved);
    nur::mount("#app", vazifa::app);
    assert_eq!(titles(&dom2), ["Saqlanadi"]);
    assert!(dom2.html().contains("0 ta faol"));
}

#[test]
fn no_leaks_after_many_operations() {
    let dom = start();
    add(&dom, "boshlang'ich");
    let base_nodes = dom.live_nodes();
    let base_handlers = nur::events::live();
    let base_reactive = nur::reactive::stats();

    for i in 0..50 {
        add(&dom, &format!("vazifa {i}"));
        dom.toggle(dom.by_class("nur-check")[1]);
        dom.click(dom.by_text("Faol").unwrap());
        dom.click(dom.by_text("Hammasi").unwrap());
        dom.click(dom.by_text("Tozalash (1)").unwrap());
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
        "voqea ishlovchilari oqmasligi kerak"
    );
    assert_eq!(
        nur::reactive::stats(),
        base_reactive,
        "signal/effektlar oqmasligi kerak"
    );
}
