//! Navigator, Dialog va bosishlarni taqsimlash (gesture arena) testlari.

use std::rc::Rc;

use nur::backend::NodeId;
use nur::mock::MockBackend;
use nur::prelude::*;

struct Home;

impl StatelessWidget for Home {
    fn build(self) -> impl Widget {
        let nav = Navigator::of();
        Scaffold::new()
            .app_bar(AppBar::new().title(Text::new("Bosh")))
            .body(Column::new().children((
                TextButton::new("Mahsulot 7").on_pressed(move || {
                    nav.push_named("/mahsulot/7");
                }),
                TextButton::new("Sozlamalar").on_pressed(move || nav.push(|| Settings)),
                TextButton::new("Yo'q sahifa").on_pressed(move || {
                    nav.push_named("/yoq");
                }),
            )))
    }
}

struct Product {
    id: u32,
}

impl StatelessWidget for Product {
    fn build(self) -> impl Widget {
        let nav = Navigator::of();
        let note = signal(String::new());
        Scaffold::new()
            .app_bar(AppBar::new().title(Text::new(format!("Mahsulot #{}", self.id))))
            .body(Column::new().children((
                TextField::new(note).hint("Izoh"),
                TextButton::new("Sozlamalar").on_pressed(move || nav.push(|| Settings)),
                TextButton::new("Boshiga").on_pressed(move || nav.pop_to_root()),
            )))
    }
}

struct Settings;

impl StatelessWidget for Settings {
    fn build(self) -> impl Widget {
        Scaffold::new().app_bar(AppBar::new().title(Text::new("Sozlamalar")))
    }
}

fn app() -> impl Widget {
    App::new()
        .home(Home)
        .route("/mahsulot/:id", |args| Product {
            id: args.parse("id").unwrap_or(0),
        })
}

/// Ko'rinib turgan (yashirilmagan) sahifaning sarlavhasi.
fn title(dom: &MockBackend) -> String {
    let visible: Vec<String> = dom
        .by_class("nur-appbar__title")
        .into_iter()
        .filter(|t| dom.is_visible(*t))
        .map(|t| dom.text(t))
        .collect();
    assert_eq!(
        visible.len(),
        1,
        "aynan bitta sahifa ko'rinadi: {visible:?}"
    );
    visible[0].clone()
}

fn back_button(dom: &MockBackend) -> Option<NodeId> {
    dom.by_attr("aria-label", "Orqaga")
        .into_iter()
        .find(|b| dom.is_visible(*b))
}

fn start() -> Rc<MockBackend> {
    let dom = MockBackend::install();
    nur::mount("#app", app).unwrap();
    dom
}

#[test]
fn push_named_pop_and_url() {
    let dom = start();
    assert_eq!(title(&dom), "Bosh");
    assert!(
        back_button(&dom).is_none(),
        "bosh sahifada orqaga tugmasi yo'q"
    );
    assert_eq!(dom.url(), "");

    dom.click(dom.by_text("Mahsulot 7").unwrap());
    assert_eq!(title(&dom), "Mahsulot #7");
    assert_eq!(dom.url(), "#/mahsulot/7");
    assert_eq!(
        dom.by_class("nur-page").len(),
        2,
        "pastdagi sahifa saqlanadi"
    );

    dom.click(back_button(&dom).expect("ichki sahifada avtomatik orqaga tugmasi"));
    dom.advance(0);
    assert_eq!(title(&dom), "Bosh");
    assert_eq!(dom.url(), "");
    assert_eq!(
        dom.by_class("nur-page").len(),
        1,
        "yopilgan sahifa tozalanadi"
    );
}

#[test]
fn anonymous_push_keeps_state_of_lower_pages() {
    let dom = start();
    dom.click(dom.by_text("Mahsulot 7").unwrap());
    let note = dom.by_class("nur-field__input")[0];
    dom.input(note, "yozib qo'ydim");

    dom.click(dom.by_text("Sozlamalar").unwrap());
    assert_eq!(title(&dom), "Sozlamalar");
    assert_eq!(
        dom.url(),
        "#/mahsulot/7",
        "nomsiz sahifa manzilni o'zgartirmaydi"
    );

    dom.back();
    assert_eq!(title(&dom), "Mahsulot #7");
    let note = dom.by_class("nur-field__input")[0];
    assert_eq!(dom.prop(note, "value").as_deref(), Some("yozib qo'ydim"));
}

#[test]
fn browser_back_forward_and_pop_to_root() {
    let dom = start();
    dom.click(dom.by_text("Mahsulot 7").unwrap());
    dom.click(dom.by_text("Sozlamalar").unwrap());
    assert_eq!(dom.by_class("nur-page").len(), 3);

    dom.back();
    dom.back();
    assert_eq!(title(&dom), "Bosh");

    // Oldinga: nomli sahifa qayta quriladi.
    dom.forward();
    assert_eq!(title(&dom), "Mahsulot #7");
    // Nomsiz sahifani qayta qurib bo'lmaydi — joyida qolamiz.
    dom.forward();
    dom.advance(0);
    assert_eq!(title(&dom), "Mahsulot #7");

    dom.click(dom.by_text("Boshiga").unwrap());
    dom.advance(0);
    assert_eq!(title(&dom), "Bosh");
    assert_eq!(dom.url(), "");
}

#[test]
fn deep_link_and_typed_urls() {
    let dom = MockBackend::install();
    dom.visit("#/mahsulot/42");
    nur::mount("#app", app).unwrap();
    assert_eq!(title(&dom), "Mahsulot #42");
    dom.back();
    assert_eq!(
        title(&dom),
        "Bosh",
        "to'g'ridan-to'g'ri havoladan keyin ham orqaga ishlaydi"
    );

    dom.visit("#/mahsulot/5");
    assert_eq!(title(&dom), "Mahsulot #5");
    dom.visit("#/umuman-yoq");
    assert_eq!(
        title(&dom),
        "Mahsulot #5",
        "noma'lum manzil — joyida qolamiz"
    );
    dom.visit("");
    assert_eq!(title(&dom), "Bosh");
}

#[test]
fn unknown_route_is_reported() {
    let dom = start();
    dom.click(dom.by_text("Yo'q sahifa").unwrap());
    assert_eq!(title(&dom), "Bosh");
    assert!(dom.logs().iter().any(|(_, m)| m.contains("/yoq")));
}

#[test]
fn navigator_does_not_leak() {
    let dom = start();
    let nodes = dom.live_nodes();
    let handlers = nur::events::live();
    let reactive = nur::reactive::stats();
    for _ in 0..20 {
        dom.click(dom.by_text("Mahsulot 7").unwrap());
        dom.click(dom.by_text("Sozlamalar").unwrap());
        dom.back();
        dom.click(dom.by_text("Boshiga").unwrap());
        dom.advance(0);
    }
    assert_eq!(dom.live_nodes(), nodes);
    assert_eq!(nur::events::live(), handlers);
    assert_eq!(nur::reactive::stats(), reactive);
}

// ───────────────────────── Dialog ─────────────────────────

fn dialog_app(log: Signal<Vec<&'static str>>) -> impl FnOnce() -> Scaffold {
    move || {
        Scaffold::new().body(Column::new().children((
            FilledButton::new("O'chirish").on_pressed(move || {
                show_dialog(move |dialog| {
                    AlertDialog::new()
                        .icon(Icons::DELETE)
                        .danger()
                        .title("Ishonchingiz komilmi?")
                        .content("Bu amalni qaytarib bo'lmaydi.")
                        .actions((
                            TextButton::new("Bekor").on_pressed(move || dialog.close()),
                            FilledButton::new("Ha").on_pressed(move || {
                                log.update(|l| l.push("o'chirildi"));
                                dialog.close();
                            }),
                        ))
                });
            }),
            TextButton::new("Majburiy").on_pressed(move || {
                show_dialog(|dialog| {
                    AlertDialog::new()
                        .title("Shartlar")
                        .dismissible(false)
                        .actions(FilledButton::new("Roziman").on_pressed(move || dialog.close()))
                });
            }),
        )))
    }
}

#[test]
fn alert_dialog_confirm_and_cancel() {
    let dom = MockBackend::install();
    let log = signal(Vec::new());
    nur::mount("#app", dialog_app(log)).unwrap();
    let app_root = dom.by_class("nur-root__app")[0];
    assert_eq!(dom.prop(app_root, "inert").as_deref(), Some("false"));

    dom.click(dom.by_text("O'chirish").unwrap());
    let panel = dom.by_class("nur-dialog")[0];
    assert_eq!(dom.attr(panel, "role").as_deref(), Some("dialog"));
    assert_eq!(dom.attr(panel, "aria-modal").as_deref(), Some("true"));
    assert_eq!(
        dom.attr(panel, "aria-label").as_deref(),
        Some("Ishonchingiz komilmi?")
    );
    assert_eq!(dom.focused(), Some(panel), "fokus dialogga o'tadi");
    assert_eq!(
        dom.prop(app_root, "inert").as_deref(),
        Some("true"),
        "orqa fon faol emas"
    );
    assert!(dom.html().contains("Bu amalni qaytarib bo'lmaydi."));
    assert_eq!(dom.by_class("nur-alert__icon--danger").len(), 1);

    dom.click(dom.by_text("Bekor").unwrap());
    assert!(dom.by_class("nur-dialog").is_empty());
    assert!(log.get_untracked().is_empty());
    assert_eq!(dom.prop(app_root, "inert").as_deref(), Some("false"));

    dom.click(dom.by_text("O'chirish").unwrap());
    dom.click(dom.by_text("Ha").unwrap());
    assert_eq!(log.get_untracked(), ["o'chirildi"]);
    assert!(dom.by_class("nur-dialog-layer").is_empty());
}

#[test]
fn dialog_dismiss_by_escape_and_barrier() {
    let dom = MockBackend::install();
    nur::mount("#app", dialog_app(signal(Vec::new()))).unwrap();

    dom.click(dom.by_text("O'chirish").unwrap());
    // Escape tugmadagi fokusdan ham ishlaydi (voqea yuqoriga ko'tariladi).
    dom.key(dom.by_text("Bekor").unwrap(), "Escape");
    assert!(dom.by_class("nur-dialog").is_empty());

    dom.click(dom.by_text("O'chirish").unwrap());
    // Panel ichini bosish yopmaydi, fonni bosish yopadi.
    dom.click(dom.by_class("nur-alert__content")[0]);
    assert_eq!(dom.by_class("nur-dialog").len(), 1);
    dom.click(dom.by_class("nur-dialog-barrier")[0]);
    assert!(dom.by_class("nur-dialog").is_empty());

    // Majburiy dialog faqat tugma bilan yopiladi.
    dom.click(dom.by_text("Majburiy").unwrap());
    dom.key(dom.by_class("nur-dialog")[0], "Escape");
    dom.click(dom.by_class("nur-dialog-barrier")[0]);
    assert_eq!(dom.by_class("nur-dialog").len(), 1);
    dom.click(dom.by_text("Roziman").unwrap());
    assert!(dom.by_class("nur-dialog").is_empty());
}

#[test]
fn stacked_dialogs_and_programmatic_close() {
    let dom = MockBackend::install();
    nur::mount("#app", || Text::new("ilova")).unwrap();
    let handlers = nur::events::live();
    let nodes = dom.live_nodes();

    let first = show_dialog(|_| Dialog::new().child(Text::new("birinchi")));
    let second = show_dialog(|_| Dialog::new().child(Text::new("ikkinchi")));
    assert_eq!(dom.by_class("nur-dialog").len(), 2);
    assert!(first.is_open() && second.is_open());

    first.close();
    assert_eq!(dom.by_class("nur-dialog").len(), 1);
    assert!(dom.html().contains("ikkinchi") && !dom.html().contains("birinchi"));
    first.close(); // takror — zararsiz
    second.close();
    assert!(!second.is_open());
    assert_eq!(nur::events::live(), handlers);
    assert_eq!(dom.live_nodes(), nodes);
}

// ───────────────────────── Bosishlarni taqsimlash ─────────────────────────

#[test]
fn inner_controls_claim_clicks_from_tappable_tile() {
    let dom = MockBackend::install();
    let taps = signal(0);
    let deletes = signal(0);
    nur::mount("#app", move || {
        ListTile::new()
            .title(Text::new("Qator"))
            .on_tap(move || taps.update(|n| *n += 1))
            .trailing(
                IconButton::new(Icons::DELETE)
                    .tooltip("O'chirish")
                    .on_pressed(move || deletes.update(|n| *n += 1)),
            )
    })
    .unwrap();

    dom.click(dom.by_text("Qator").unwrap());
    assert_eq!((taps.get_untracked(), deletes.get_untracked()), (1, 0));

    let delete = dom.by_attr("aria-label", "O'chirish")[0];
    dom.click(delete);
    assert_eq!(
        (taps.get_untracked(), deletes.get_untracked()),
        (1, 1),
        "ichki tugma bosilsa qator bosilmaydi"
    );
    // Ichki belgi (span) ustidan bosish ham tugmaniki.
    dom.click(dom.by_class("nur-icon")[0]);
    assert_eq!((taps.get_untracked(), deletes.get_untracked()), (1, 2));

    let tile = dom.by_class("nur-tile")[0];
    dom.key(tile, "Enter");
    dom.key(tile, " ");
    assert_eq!(taps.get_untracked(), 3, "klaviatura bilan ham ochiladi");
    dom.key(delete, "Enter");
    assert_eq!(taps.get_untracked(), 3);
}

// ───────────────────────── Drawer, BottomSheet, Tabs ─────────────────────────

#[test]
fn drawer_menu_button_and_navigator_inside_overlays() {
    let dom = MockBackend::install();
    nur::mount("#app", || {
        App::new()
            .home(
                Scaffold::new()
                    .app_bar(AppBar::new().title(Text::new("Bosh")))
                    .drawer(|| {
                        // Drawer ilova ildizida chiziladi — Navigator baribir topiladi.
                        let nav = Navigator::of();
                        let menu = DialogRef::of().expect("drawer dialog ichida");
                        Drawer::new()
                            .header(Text::new("Menyu sarlavhasi"))
                            .children(ListTile::new().title(Text::new("Mahsulot 7")).on_tap(
                                move || {
                                    menu.close();
                                    nav.push_named("/mahsulot/7");
                                },
                            ))
                    }),
            )
            .route("/mahsulot/:id", |args| Product {
                id: args.parse("id").unwrap_or(0),
            })
    })
    .unwrap();

    let open = dom.by_attr("aria-label", "Menyu")[0];
    dom.click(open);
    assert_eq!(dom.by_class("nur-drawer").len(), 1);
    assert!(dom.html().contains("Menyu sarlavhasi"));
    dom.click(dom.by_text("Mahsulot 7").unwrap());
    assert!(dom.by_class("nur-drawer").is_empty());
    assert_eq!(title(&dom), "Mahsulot #7");

    dom.back();
    dom.click(open);
    assert_eq!(
        dom.prop(dom.by_class("nur-root__app")[0], "inert")
            .as_deref(),
        Some("true")
    );
    dom.key(dom.by_class("nur-drawer")[0], "Escape");
    assert!(dom.by_class("nur-drawer").is_empty());
}

#[test]
fn bottom_sheet_and_handlers_without_owner() {
    let dom = MockBackend::install();
    let picked = signal(None::<&'static str>);
    nur::mount("#app", move || {
        FilledButton::new("Ulashish").on_pressed(move || {
            // Ishlovchi ichida (owner yo'q) — xizmatlar ilova ildizidan topiladi.
            show_bottom_sheet(move |sheet| {
                Column::new().children((
                    ListTile::new().title(Text::new("Havola")).on_tap(move || {
                        picked.set(Some("havola"));
                        sheet.close();
                    }),
                    ListTile::new()
                        .title(Text::new("Telegram"))
                        .on_tap(move || {
                            picked.set(Some("telegram"));
                            sheet.close();
                        }),
                ))
            });
        })
    })
    .unwrap();

    dom.click(dom.by_text("Ulashish").unwrap());
    assert_eq!(dom.by_class("nur-sheet").len(), 1);
    assert_eq!(dom.by_class("nur-sheet__handle").len(), 1);
    dom.click(dom.by_text("Telegram").unwrap());
    assert_eq!(picked.get_untracked(), Some("telegram"));
    assert!(dom.by_class("nur-sheet").is_empty());
}

#[test]
fn tab_bar_generic_values_and_tabs_keep_state() {
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum View {
        List,
        Grid,
    }
    let dom = MockBackend::install();
    let view = signal(View::List);
    nur::mount("#app", move || {
        Column::new().children((
            TabBar::new(view)
                .tab(View::List, "Ro'yxat")
                .badge("3")
                .tab_icon(View::Grid, Icons::MENU, "To'r"),
            Tabs::new()
                .tab("Birinchi", TextField::new(signal(String::new())))
                .tab("Ikkinchi", Text::new("ikkinchi tarkib")),
        ))
    })
    .unwrap();

    let tabs = dom.by_class("nur-tab");
    assert_eq!(dom.attr(tabs[0], "role").as_deref(), Some("tab"));
    assert_eq!(dom.attr(tabs[0], "tabindex").as_deref(), Some("0"));
    assert_eq!(dom.attr(tabs[1], "tabindex").as_deref(), Some("-1"));
    assert_eq!(dom.text(dom.by_class("nur-tab__badge")[0]), "3");
    dom.key(tabs[0], "End");
    assert_eq!(view.get_untracked(), View::Grid);
    assert_eq!(dom.focused(), Some(tabs[1]));

    // Tabs: yashirilgan yorliq holatini yo'qotmaydi.
    let input = dom.by_class("nur-field__input")[0];
    dom.input(input, "saqlanadi");
    dom.click(dom.by_text("Ikkinchi").unwrap());
    assert!(!dom.is_visible(input));
    dom.click(dom.by_text("Birinchi").unwrap());
    assert!(dom.is_visible(input));
    assert_eq!(dom.prop(input, "value").as_deref(), Some("saqlanadi"));
}

#[test]
fn transition_direction_follows_navigation() {
    let dom = start();
    let nav = dom.by_class("nur-navigator")[0];
    assert_eq!(dom.attr(nav, "data-dir").as_deref(), Some("forward"));
    dom.click(dom.by_text("Mahsulot 7").unwrap());
    assert_eq!(dom.attr(nav, "data-dir").as_deref(), Some("forward"));
    dom.click(back_button(&dom).unwrap());
    assert_eq!(dom.attr(nav, "data-dir").as_deref(), Some("back"));
    dom.click(dom.by_text("Sozlamalar").unwrap());
    assert_eq!(dom.attr(nav, "data-dir").as_deref(), Some("forward"));
    dom.back();
    dom.advance(0);
    assert_eq!(dom.attr(nav, "data-dir").as_deref(), Some("back"));
}
