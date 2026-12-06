//! Ilova ko'rinishi — Nur widgetlari bilan, Flutter uslubida.
//!
//! Sahifalar:
//! - `/` — vazifalar ro'yxati ([`HomePage`])
//! - `/vazifa/:id` — bitta vazifa ([`TaskPage`]): nomini o'zgartirish, holat, o'chirish

use nur::prelude::*;

use crate::model::{Filter, Task, Tasks};

const TASKS_KEY: &str = "vazifa";
const THEME_KEY: &str = "vazifa.theme";

/// Ilova holati. `Copy` — istalgan widgetga bemalol uzatiladi.
#[derive(Clone, Copy)]
pub struct Store {
    pub tasks: Signal<Tasks>,
    pub filter: Signal<Filter>,
    pub theme: Signal<ThemeMode>,
}

impl Store {
    /// Saqlangan holatni yuklaydi va har o'zgarishda avtomatik saqlaydi.
    fn load() -> Self {
        let tasks = signal(
            nur::storage::get(TASKS_KEY)
                .and_then(|s| Tasks::parse(&s))
                .unwrap_or_default(),
        );
        let theme = signal(
            nur::storage::get(THEME_KEY)
                .and_then(|s| ThemeMode::parse(&s))
                .unwrap_or_default(),
        );
        effect(move || tasks.with(|t| nur::storage::set(TASKS_KEY, &t.serialize())));
        effect(move || nur::storage::set(THEME_KEY, theme.get().as_str()));
        Self {
            tasks,
            filter: signal(Filter::All),
            theme,
        }
    }

    /// Vazifani o'chiradi va "Qaytarish" tugmali xabar ko'rsatadi.
    fn delete_with_undo(self, id: u64, messenger: Messenger) {
        let tasks = self.tasks;
        if let Some((index, task)) = tasks.update(|t| t.take(id)) {
            let message = format!("«{}» o'chirildi", task.title);
            messenger.show(SnackBar::new(message).action("Qaytarish", move || {
                tasks.update(|t| t.restore(index, task.clone()));
            }));
        }
    }
}

pub fn app() -> impl Widget {
    let store = Store::load();

    App::new()
        .theme_mode(store.theme)
        .home(HomePage { store })
        .route("/vazifa/:id", move |args| TaskPage {
            store,
            id: args.parse("id").unwrap_or(u64::MAX),
        })
}

/// Barcha sahifalar uchun umumiy skelet: tor ustun, chekinishlar.
fn page(app_bar: AppBar, body: impl Widget + 'static) -> Scaffold {
    Scaffold::new()
        .app_bar(app_bar)
        .body(ConstrainedBox::max_width(
            680,
            Padding::new(EdgeInsets::symmetric(16, 24), body),
        ))
}

// ───────────────────────── Bosh sahifa ─────────────────────────

struct HomePage {
    store: Store,
}

impl StatelessWidget for HomePage {
    fn build(self) -> impl Widget {
        let store = self.store;
        page(
            AppBar::new()
                .leading(Icon::new(Icons::CHECKLIST).size(26).color(Color::PRIMARY))
                .title(Text::new("Vazifa"))
                .actions((
                    IconButton::new(Icons::INFO)
                        .tooltip("Ilova haqida")
                        .on_pressed(show_about),
                    ThemeToggle { theme: store.theme },
                )),
            Column::new().spacing(16).children((
                Composer { store },
                Show::when(move || store.tasks.with(Tasks::is_empty), || EmptyState)
                    .otherwise(move || TaskBoard { store }),
                Text::new("Maslahat: batafsil ko'rish va tahrirlash uchun vazifani bosing")
                    .caption()
                    .align(TextAlign::Center),
            )),
        )
    }
}

/// "Ilova haqida" dialogi.
fn show_about() {
    show_dialog(|dialog| {
        AlertDialog::new()
            .icon(Icons::CHECKLIST)
            .title("Vazifa haqida")
            .content(Column::new().spacing(8).children((
                Text::new("Rust'da 0 dan yozilgan Nur UI tizimidagi namunaviy ilova."),
                Text::new("Ma'lumotlar faqat shu brauzerda saqlanadi.").caption(),
            )))
            .actions(FilledButton::new("Yopish").on_pressed(move || dialog.close()))
    });
}

/// Mavzu almashtirgich: Tizim → Yorug' → Qorong'i.
struct ThemeToggle {
    theme: Signal<ThemeMode>,
}

impl StatelessWidget for ThemeToggle {
    fn build(self) -> impl Widget {
        let theme = self.theme;
        IconButton::new(move || match theme.get() {
            ThemeMode::System => Icons::CONTRAST,
            ThemeMode::Light => Icons::SUN,
            ThemeMode::Dark => Icons::MOON,
        })
        .tooltip("Mavzuni almashtirish")
        .on_pressed(move || theme.update(|t| *t = t.next()))
    }
}

/// Yangi vazifa qo'shish kartasi.
struct Composer {
    store: Store,
}

impl StatelessWidget for Composer {
    fn build(self) -> impl Widget {
        let tasks = self.store.tasks;
        let draft = signal(String::new());
        let error = signal(None::<String>);

        let submit = move || match Tasks::validate(&draft.get_untracked()) {
            Ok(title) => {
                let title = title.to_owned();
                let _ = tasks.update(|t| t.add(&title));
                draft.set(String::new());
                error.set(None);
            }
            Err(e) => error.set(Some(e.to_string())),
        };

        Card::new().padding(EdgeInsets::all(12)).child(
            Row::new()
                .spacing(8)
                .cross_axis(CrossAxisAlignment::Start)
                .children((
                    Expanded::new(
                        TextField::new(draft)
                            .hint("Nima qilish kerak?")
                            .prefix_icon(Icons::ADD)
                            .max_length(Tasks::MAX_TITLE)
                            .autofocus()
                            .error(move || error.get())
                            .on_changed(move |_| error.set(None))
                            .on_submitted(move |_| submit()),
                    ),
                    FilledButton::new("Qo'shish").large().on_pressed(submit),
                )),
        )
    }
}

/// Hali vazifa yo'qligidagi ko'rinish.
struct EmptyState;

impl StatelessWidget for EmptyState {
    fn build(self) -> impl Widget {
        Card::new().padding(EdgeInsets::symmetric(24, 48)).child(
            Column::new()
                .spacing(10)
                .cross_axis(CrossAxisAlignment::Center)
                .children((
                    Container::new()
                        .padding(EdgeInsets::all(16))
                        .color(Color::PRIMARY_SOFT)
                        .radius(999)
                        .child(Icon::new(Icons::INBOX).size(32).color(Color::PRIMARY)),
                    Text::new("Hozircha vazifa yo'q").title(),
                    Text::new("Yuqoridagi maydonga birinchi vazifangizni yozing")
                        .caption()
                        .align(TextAlign::Center),
                )),
        )
    }
}

/// Vazifalar ro'yxati: sarlavha, jarayon, ro'yxat, filtr.
struct TaskBoard {
    store: Store,
}

impl StatelessWidget for TaskBoard {
    fn build(self) -> impl Widget {
        let store = self.store;
        let (tasks, filter) = (store.tasks, store.filter);
        let visible = memo(move || tasks.with(|t| t.visible(filter.get())));
        let messenger = Messenger::of();

        let mut segments = SegmentedButton::new(filter);
        for (value, label) in Filter::OPTIONS {
            segments = segments.segment(value, label);
        }

        let clear_done = move || {
            let taken = tasks.update(Tasks::take_done);
            let count = taken.len();
            let mut taken = Some(taken);
            messenger.show(
                SnackBar::new(format!("{count} ta bajarilgan vazifa tozalandi")).action(
                    "Qaytarish",
                    move || {
                        if let Some(taken) = taken.take() {
                            tasks.update(|t| t.restore_all(taken));
                        }
                    },
                ),
            );
        };

        Card::new().child(
            Column::new().children((
                Padding::new(
                    EdgeInsets::ltrb(18, 16, 18, 16),
                    Column::new().spacing(12).children((
                        Row::new().spacing(8).children((
                            Expanded::new(Text::new("Vazifalar").title()),
                            Chip::new(move || format!("{} faol", tasks.with(Tasks::active_count)))
                                .primary(),
                            Chip::new(move || format!("{} tayyor", tasks.with(Tasks::done_count)))
                                .icon(Icons::CHECK)
                                .success(),
                        )),
                        LinearProgress::new(move || tasks.with(Tasks::progress)),
                    )),
                ),
                Divider::new(),
                ListView::builder(
                    move || visible.get(),
                    |task: &Task| task.id,
                    move |task| TaskTile { task, store },
                ),
                Show::when(
                    move || visible.with(Vec::is_empty),
                    move || {
                        Padding::all(
                            28,
                            Text::new(match filter.get_untracked() {
                                Filter::Done => "Hali bajarilgan vazifa yo'q",
                                _ => "Hammasi bajarilgan — barakalla!",
                            })
                            .caption()
                            .align(TextAlign::Center),
                        )
                    },
                ),
                Divider::new(),
                Padding::new(
                    EdgeInsets::symmetric(12, 10),
                    Row::new()
                        .spacing(8)
                        .main_axis(MainAxisAlignment::SpaceBetween)
                        .children((
                            segments,
                            IconButton::new(Icons::SWEEP)
                                .tooltip("Bajarilganlarni tozalash")
                                .enabled(move || tasks.with(|t| t.done_count() > 0))
                                .on_pressed(clear_done),
                        )),
                ),
            )),
        )
    }
}

/// Ro'yxatdagi bitta vazifa. Bosilsa — vazifa sahifasi ochiladi.
struct TaskTile {
    task: Task,
    store: Store,
}

impl StatelessWidget for TaskTile {
    fn build(self) -> impl Widget {
        let Task { id, title, done } = self.task;
        let store = self.store;
        let tasks = store.tasks;
        let messenger = Messenger::of();
        let nav = Navigator::of();

        ListTile::new()
            .leading(
                Checkbox::new(done)
                    .semantic_label("Bajarildi")
                    .on_changed(move |_| {
                        tasks.update(|t| t.toggle(id));
                    }),
            )
            .title(Text::new(title).strikethrough(done))
            .on_tap(move || {
                nav.push_named(&format!("/vazifa/{id}"));
            })
            .trailing((
                IconButton::new(Icons::DELETE)
                    .tooltip("O'chirish")
                    .danger()
                    .on_pressed(move || store.delete_with_undo(id, messenger)),
                Icon::new(Icons::CHEVRON_RIGHT).size(20).color(Color::MUTED),
            ))
    }
}

// ───────────────────────── Vazifa sahifasi ─────────────────────────

struct TaskPage {
    store: Store,
    id: u64,
}

impl StatelessWidget for TaskPage {
    fn build(self) -> impl Widget {
        let Self { store, id } = self;
        let tasks = store.tasks;
        let exists = memo(move || tasks.with(|t| t.get(id).is_some()));
        let nav = Navigator::of();
        let messenger = Messenger::of();

        let confirm_delete = move || {
            let title = tasks.with_untracked(|t| t.get(id).map(|t| t.title.clone()));
            let Some(title) = title else { return };
            show_dialog(move |dialog| {
                AlertDialog::new()
                    .icon(Icons::DELETE)
                    .danger()
                    .title("Vazifani o'chirasizmi?")
                    .content(format!("«{title}» ro'yxatdan olib tashlanadi."))
                    .actions((
                        TextButton::new("Bekor qilish").on_pressed(move || dialog.close()),
                        FilledButton::new("O'chirish").on_pressed(move || {
                            dialog.close();
                            nav.pop();
                            store.delete_with_undo(id, messenger);
                        }),
                    ))
            });
        };

        page(
            AppBar::new().title(Text::new("Vazifa")).actions(Show::when(
                move || exists.get(),
                move || {
                    IconButton::new(Icons::DELETE)
                        .tooltip("Vazifani o'chirish")
                        .danger()
                        .on_pressed(confirm_delete)
                },
            )),
            Show::when(move || exists.get(), move || TaskEditor { store, id })
                .otherwise(move || NotFound { nav }),
        )
    }
}

/// Vazifani tahrirlash kartasi.
struct TaskEditor {
    store: Store,
    id: u64,
}

impl StatelessWidget for TaskEditor {
    fn build(self) -> impl Widget {
        let Self { store, id } = self;
        let tasks = store.tasks;
        let saved = move || {
            tasks.with_untracked(|t| t.get(id).map(|t| t.title.clone()).unwrap_or_default())
        };
        let done = memo(move || tasks.with(|t| t.get(id).is_some_and(|t| t.done)));
        let draft = signal(saved());
        let error = signal(None::<String>);
        let messenger = Messenger::of();

        let save = move || {
            let new_title = draft.get_untracked();
            if new_title.trim() == saved() {
                return;
            }
            match tasks.update(|t| t.rename(id, &new_title)) {
                Ok(()) => {
                    draft.set(saved());
                    error.set(None);
                    messenger.show(SnackBar::new("Saqlandi").duration(2000));
                }
                Err(e) => error.set(Some(e.to_string())),
            }
        };

        Column::new().spacing(16).children((
            Card::new().padding(EdgeInsets::all(20)).child(
                Column::new().spacing(16).children((
                    TextField::new(draft)
                        .label("Nomi")
                        .max_length(Tasks::MAX_TITLE)
                        .error(move || error.get())
                        .on_changed(move |_| error.set(None))
                        .on_submitted(move |_| save())
                        .on_escape(move || {
                            draft.set(saved());
                            error.set(None);
                        })
                        .on_blur(save),
                    Divider::new(),
                    Row::new().spacing(12).children((
                        Expanded::new(
                            Column::new().children((
                                Text::new("Bajarildi").label(),
                                Text::new(move || {
                                    if done.get() {
                                        "Vazifa bajarilgan"
                                    } else {
                                        "Hali bajarilmagan"
                                    }
                                })
                                .caption(),
                            )),
                        ),
                        Switch::new(move || done.get())
                            .semantic_label("Bajarildi")
                            .on_changed(move |_| {
                                tasks.update(|t| t.toggle(id));
                            }),
                    )),
                )),
            ),
            Text::new("Enter — saqlash, Escape — bekor qilish")
                .caption()
                .align(TextAlign::Center),
        ))
    }
}

/// Vazifa topilmadi (o'chirilgan yoki noto'g'ri havola).
struct NotFound {
    nav: NavigatorState,
}

impl StatelessWidget for NotFound {
    fn build(self) -> impl Widget {
        let nav = self.nav;
        Card::new().padding(EdgeInsets::symmetric(24, 48)).child(
            Column::new()
                .spacing(12)
                .cross_axis(CrossAxisAlignment::Center)
                .children((
                    Container::new()
                        .padding(EdgeInsets::all(16))
                        .color(Color::SURFACE_VARIANT)
                        .radius(999)
                        .child(Icon::new(Icons::WARNING).size(32).color(Color::MUTED)),
                    Text::new("Vazifa topilmadi").title(),
                    Text::new("U o'chirilgan yoki havola noto'g'ri bo'lishi mumkin")
                        .caption()
                        .align(TextAlign::Center),
                    TonalButton::new("Bosh sahifaga").on_pressed(move || nav.pop_to_root()),
                )),
        )
    }
}
