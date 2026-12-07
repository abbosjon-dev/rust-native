//! README dagi misollar haqiqatan kompilyatsiya bo'lishi va ishlashini tekshiradi.

use nur::prelude::*;
fn app() -> impl Widget {
    let count = signal(0);
    Scaffold::new()
        .app_bar(AppBar::new().title(Text::new("Hisoblagich")))
        .body(Center::new(
            Column::new()
                .spacing(16)
                .cross_axis(CrossAxisAlignment::Center)
                .children((
                    Text::new(move || format!("Hisob: {}", count.get())).headline(),
                    Row::new().spacing(8).children((
                        OutlinedButton::new("−1").on_pressed(move || count.update(|n| *n -= 1)),
                        FilledButton::new("+1")
                            .icon(Icons::ADD)
                            .on_pressed(move || count.update(|n| *n += 1)),
                    )),
                    Show::when(
                        move || count.get() > 10,
                        || Chip::new("Katta son!").primary(),
                    ),
                )),
        ))
}
struct Greeting {
    name: String,
}
impl StatelessWidget for Greeting {
    fn build(self) -> impl Widget {
        Card::new().child(
            ListTile::new()
                .leading(Icon::new(Icons::STAR).color(Color::PRIMARY))
                .title(Text::new(format!("Salom, {}!", self.name)))
                .subtitle(Text::new("Nur widgetlari bilan yozildi")),
        )
    }
}
#[test]
fn readme() {
    let dom = nur::mock::MockBackend::install();
    nur::mount("#app", app).unwrap();
    dom.click(dom.by_text("+1").unwrap());
    assert!(dom.html().contains("Hisob: 1"));
    let _ = Greeting { name: "a".into() }.into_view();
}

// ───────── README: Navigator va Dialog ─────────

struct HomePage;
struct ProductPage {
    id: u32,
}

impl StatelessWidget for HomePage {
    fn build(self) -> impl Widget {
        let nav = Navigator::of();
        Scaffold::new()
            .app_bar(AppBar::new().title(Text::new("Do'kon")))
            .body(FilledButton::new("7-mahsulot").on_pressed(move || {
                nav.push_named("/mahsulot/7");
            }))
    }
}

impl StatelessWidget for ProductPage {
    fn build(self) -> impl Widget {
        let deleted = signal(false);
        let delete = move || deleted.set(true);
        Scaffold::new()
            .app_bar(AppBar::new().title(Text::new(format!("Mahsulot {}", self.id))))
            .body(FilledButton::new("O'chirish").on_pressed(move || {
                show_dialog(move |dialog| {
                    AlertDialog::new()
                        .icon(Icons::DELETE)
                        .danger()
                        .title("Vazifani o'chirasizmi?")
                        .content("Bu amalni ortga qaytarib bo'lmaydi.")
                        .actions((
                            TextButton::new("Bekor qilish").on_pressed(move || dialog.close()),
                            FilledButton::new("O'chirish").on_pressed(move || {
                                delete();
                                dialog.close();
                            }),
                        ))
                });
            }))
    }
}

fn shop() -> impl Widget {
    let theme = signal(ThemeMode::Light);
    App::new()
        .theme_mode(theme)
        .home(HomePage)
        .route("/mahsulot/:id", |args| ProductPage {
            id: args.parse("id").unwrap_or(0),
        })
}

#[test]
fn readme_navigation_and_dialog() {
    let dom = nur::mock::MockBackend::install();
    nur::mount("#app", shop).unwrap();
    dom.click(dom.by_text("7-mahsulot").unwrap());
    assert_eq!(dom.url(), "#/mahsulot/7");
    assert!(dom.html().contains("Mahsulot 7"));
    dom.click(dom.by_text("O'chirish").unwrap());
    assert_eq!(dom.by_class("nur-dialog").len(), 1);
    dom.click(dom.by_text("Bekor qilish").unwrap());
    assert!(dom.by_class("nur-dialog").is_empty());
}

#[test]
fn readme_drawer_sheet_tabs() {
    #[derive(Clone, Copy, PartialEq)]
    enum Filter {
        All,
    }
    struct Overview;
    impl StatelessWidget for Overview {
        fn build(self) -> impl Widget {
            Text::new("umumiy")
        }
    }
    let dom = nur::mock::MockBackend::install();
    nur::mount("#app", || {
        let filter = signal(Filter::All);
        let count = signal(3);
        App::new()
            .home(
                Scaffold::new()
                    .app_bar(AppBar::new().title(Text::new("Vazifa")))
                    .drawer(|| {
                        Drawer::new().children((ListTile::new()
                            .title(Text::new("Statistika"))
                            .on_tap(|| {
                                Navigator::of().push_named("/statistika");
                            }),))
                    })
                    .body(
                        Column::new().children((
                            TabBar::new(filter)
                                .tab(Filter::All, "Hammasi")
                                .badge(move || count.get().to_string()),
                            FilledButton::new("Panel").on_pressed(|| {
                                show_bottom_sheet(|sheet| {
                                    ListTile::new()
                                        .title(Text::new("Hammasini belgilash"))
                                        .on_tap(move || sheet.close())
                                });
                            }),
                        )),
                    ),
            )
            .route("/statistika", |_| {
                Tabs::new()
                    .tab_icon(Icons::CHART, "Umumiy", Overview)
                    .tab("Bajarilgan", Text::new("ro'yxat"))
            })
    })
    .unwrap();
    assert_eq!(dom.text(dom.by_class("nur-tab__badge")[0]), "3");
    dom.click(dom.by_text("Panel").unwrap());
    dom.click(dom.by_text("Hammasini belgilash").unwrap());
    assert!(dom.by_class("nur-sheet").is_empty());
    dom.click(dom.by_attr("aria-label", "Menyu")[0]);
    dom.click(dom.by_text("Statistika").unwrap());
    assert_eq!(dom.url(), "#/statistika");
    assert!(dom.html().contains("umumiy"));
}
