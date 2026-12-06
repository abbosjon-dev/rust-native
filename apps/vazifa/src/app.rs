//! Ilova ko'rinishi — Nur widgetlari bilan, Flutter uslubida.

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
}

pub fn app() -> impl Widget {
    let store = Store::load();

    Scaffold::new()
        .theme_mode(store.theme)
        .app_bar(
            AppBar::new()
                .leading(Icon::new(Icons::CHECKLIST).size(26).color(Color::PRIMARY))
                .title(Text::new("Vazifa"))
                .actions((ThemeToggle { theme: store.theme },)),
        )
        .body(ConstrainedBox::max_width(
            680,
            Padding::new(
                EdgeInsets::symmetric(16, 24),
                Column::new().spacing(16).children((
                    Composer { store },
                    Show::when(move || store.tasks.with(Tasks::is_empty), || EmptyState)
                        .otherwise(move || TaskBoard { store }),
                    Text::new("Maslahat: tahrirlash uchun vazifani ikki marta bosing")
                        .caption()
                        .align(TextAlign::Center),
                )),
            ),
        ))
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

/// Bitta vazifa qatori.
struct TaskTile {
    task: Task,
    store: Store,
}

impl StatelessWidget for TaskTile {
    fn build(self) -> impl Widget {
        let Task { id, title, done } = self.task;
        let tasks = self.store.tasks;
        let messenger = Messenger::of();
        let editing = signal(false);
        let draft = signal(title.clone());

        let delete = move || {
            if let Some((index, task)) = tasks.update(|t| t.take(id)) {
                let message = format!("«{}» o'chirildi", task.title);
                messenger.show(SnackBar::new(message).action("Qaytarish", move || {
                    tasks.update(|t| t.restore(index, task.clone()));
                }));
            }
        };
        let commit = move || {
            if !editing.get_untracked() {
                return; // Enter va blur ikkalasi kelsa — bir marta
            }
            editing.set(false);
            let new_title = draft.get_untracked();
            if new_title.trim().is_empty() {
                delete();
            } else {
                let _ = tasks.update(|t| t.rename(id, &new_title));
            }
        };
        let cancel = {
            let title = title.clone();
            move || {
                draft.set(title.clone());
                editing.set(false);
            }
        };

        ListTile::new()
            .leading(
                Checkbox::new(done)
                    .semantic_label("Bajarildi")
                    .on_changed(move |_| {
                        tasks.update(|t| t.toggle(id));
                    }),
            )
            .title(
                Show::when(
                    move || editing.get(),
                    move || {
                        TextField::new(draft)
                            .dense()
                            .autofocus()
                            .max_length(Tasks::MAX_TITLE)
                            .on_submitted(move |_| commit())
                            .on_escape(cancel.clone())
                            .on_blur(commit)
                    },
                )
                .otherwise(move || Text::new(title.clone()).strikethrough(done)),
            )
            .on_double_tap(move || editing.set(true))
            .trailing((
                Show::when(
                    move || !editing.get(),
                    move || {
                        IconButton::new(Icons::EDIT)
                            .tooltip("Tahrirlash")
                            .on_pressed(move || editing.set(true))
                    },
                ),
                IconButton::new(Icons::DELETE)
                    .tooltip("O'chirish")
                    .danger()
                    .on_pressed(delete),
            ))
    }
}
