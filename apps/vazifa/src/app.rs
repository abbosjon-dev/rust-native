//! Ilova ko'rinishi — Nur widgetlari bilan, Flutter uslubida.
//!
//! Sahifalar:
//! - `/` — vazifalar ro'yxati ([`HomePage`])
//! - `/vazifa/:id` — bitta vazifa ([`TaskPage`]): nomini o'zgartirish, holat, o'chirish
//! - `/statistika` — umumiy ko'rsatkichlar va ro'yxatlar yorliqlarda ([`StatsPage`])

use nur::prelude::*;

use crate::model::{
    Completion, Due, Filter, Priority, Repeat, Sort, Step, Task, Tasks, WEEKDAYS, format_date,
    weekday,
};

const TASKS_KEY: &str = "vazifa";
const THEME_KEY: &str = "vazifa.theme";
const SORT_KEY: &str = "vazifa.sort";

/// Ilova holati. `Copy` — istalgan widgetga bemalol uzatiladi.
#[derive(Clone, Copy)]
pub struct Store {
    pub tasks: Signal<Tasks>,
    pub filter: Signal<Filter>,
    pub search: Signal<String>,
    pub sort: Signal<Sort>,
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
        let sort = signal(
            nur::storage::get(SORT_KEY)
                .and_then(|s| Sort::parse(&s))
                .unwrap_or_default(),
        );
        effect(move || nur::storage::set(THEME_KEY, theme.get().as_str()));
        effect(move || nur::storage::set(SORT_KEY, sort.get().as_str()));
        Self {
            tasks,
            filter: signal(Filter::All),
            search: signal(String::new()),
            sort,
            theme,
        }
    }

    /// Bajarilganlarni tozalaydi va "Qaytarish" tugmali xabar ko'rsatadi.
    fn clear_done_with_undo(self, messenger: Messenger) {
        let tasks = self.tasks;
        let taken = tasks.update(Tasks::take_done);
        if taken.is_empty() {
            return;
        }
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
    }

    /// Vazifani belgilaydi. Takrorlanadigan vazifa keyingi muddatga o'tadi —
    /// buni xabar bilan aytamiz va "Qaytarish" imkonini beramiz.
    fn complete(self, id: u64, messenger: Messenger) {
        let tasks = self.tasks;
        let Some(before) = tasks.with_untracked(|t| t.get(id).cloned()) else {
            return;
        };
        let today = nur::today();
        let result = tasks.update(|t| t.complete(id, &today));
        if let Completion::Rescheduled(next) = result {
            let when = format_date(&next).unwrap_or(next);
            let mut before = Some(before);
            messenger.show(
                SnackBar::new(format!("Bajarildi. Keyingi muddat: {when}")).action(
                    "Qaytarish",
                    move || {
                        if let Some(task) = before.take() {
                            tasks.update(|t| {
                                t.replace(task);
                                t.record(&today, false);
                            });
                        }
                    },
                ),
            );
        }
    }

    /// Barcha vazifalarni matnli faylga beradi.
    fn export(self, messenger: Messenger) {
        let data = self.tasks.with_untracked(Tasks::serialize);
        let count = self.tasks.with_untracked(Tasks::len);
        nur::save_file(
            &format!("vazifalar-{}.txt", nur::today()),
            "text/plain;charset=utf-8",
            &data,
        );
        messenger.show(SnackBar::new(format!("{count} ta vazifa faylga saqlandi")));
    }

    /// Fayldagi vazifalarni qo'shadi; "Qaytarish" import'dan oldingi holatga qaytaradi.
    fn import(self, file: PickedFile, messenger: Messenger) {
        let Some(incoming) = Tasks::parse(&file.text) else {
            messenger.show(SnackBar::new(format!(
                "«{}» — Vazifa fayli emas",
                file.name
            )));
            return;
        };
        let tasks = self.tasks;
        let before = tasks.get_untracked();
        let added = tasks.update(|t| t.merge(incoming));
        if added == 0 {
            messenger.show(SnackBar::new(
                "Yangi vazifa topilmadi — hammasi allaqachon bor",
            ));
            return;
        }
        let mut before = Some(before);
        messenger.show(
            SnackBar::new(format!("{added} ta vazifa qo'shildi")).action("Qaytarish", move || {
                if let Some(before) = before.take() {
                    tasks.set(before);
                }
            }),
        );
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

/// Ilova nomi (oyna/varaq sarlavhasi).
const APP_TITLE: &str = "Vazifa";

pub fn app() -> impl Widget {
    let store = Store::load();
    nur::document_title(|| APP_TITLE.to_owned());

    App::new()
        .theme_mode(store.theme)
        .home(HomePage { store })
        .route("/vazifa/:id", move |args| TaskPage {
            store,
            id: args.parse("id").unwrap_or(u64::MAX),
        })
        .route("/statistika", move |_| StatsPage { store })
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
        let messenger = Messenger::of();
        page(
            AppBar::new()
                .title(Row::new().spacing(10).children((
                    Icon::new(Icons::CHECKLIST).size(26).color(Color::PRIMARY),
                    Text::new("Vazifa"),
                )))
                .actions((
                    ThemeToggle { theme: store.theme },
                    IconButton::new(Icons::MORE)
                        .tooltip("Boshqa amallar")
                        .on_pressed(move || show_actions(store, messenger)),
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
        .drawer(main_menu)
    }
}

/// Chap menyu: sahifalar va "Ilova haqida".
fn main_menu() -> Drawer {
    let nav = Navigator::of();
    let menu = DialogRef::of();
    let close = move || {
        if let Some(menu) = menu {
            menu.close();
        }
    };
    let on_page = move |path: &'static str| move || nav.current_path() == path;
    let go = move |path: &'static str| {
        move || {
            close();
            if nav.current_path() != path {
                nav.pop_to_root();
                if path != "/" {
                    nav.push_named(path);
                }
            }
        }
    };
    Drawer::new()
        .header(
            Row::new().spacing(12).children((
                Container::new()
                    .padding(EdgeInsets::all(10))
                    .color(Color::PRIMARY_SOFT)
                    .radius(14)
                    .child(Icon::new(Icons::CHECKLIST).size(24).color(Color::PRIMARY)),
                Column::new().children((
                    Text::new("Vazifa").title(),
                    Text::new("Nur UI namunasi").caption(),
                )),
            )),
        )
        .children((
            ListTile::new()
                .leading(Icon::new(Icons::CHECKLIST))
                .title(Text::new("Vazifalar"))
                .selected(on_page("/"))
                .on_tap(go("/")),
            ListTile::new()
                .leading(Icon::new(Icons::CHART))
                .title(Text::new("Statistika"))
                .selected(on_page("/statistika"))
                .on_tap(go("/statistika")),
            ListTile::new()
                .leading(Icon::new(Icons::INFO))
                .title(Text::new("Ilova haqida"))
                .on_tap(move || {
                    close();
                    show_about();
                }),
        ))
}

/// "Boshqa amallar" pastki paneli.
fn show_actions(store: Store, messenger: Messenger) {
    let tasks = store.tasks;
    show_bottom_sheet(move |sheet| {
        Column::new().spacing(4).children((
            Padding::new(EdgeInsets::ltrb(16, 0, 16, 8), Text::new("Amallar").title()),
            Show::when(
                move || tasks.with(Tasks::is_empty),
                || {
                    Padding::all(
                        16,
                        Text::new("Vazifa qo'shilgach, bu yerda amallar paydo bo'ladi").caption(),
                    )
                },
            )
            .otherwise(move || {
                Column::new().children((
                    ListTile::new()
                        .leading(Icon::new(Icons::CHECK_CIRCLE))
                        .title(Text::new(move || {
                            if tasks.with(Tasks::all_done) {
                                "Hammasini faol qilish"
                            } else {
                                "Hammasini bajarilgan deb belgilash"
                            }
                        }))
                        .on_tap(move || {
                            tasks.update(|t| t.toggle_all(&nur::today()));
                            sheet.close();
                        }),
                    Show::when(
                        move || tasks.with(|t| t.done_count() > 0),
                        move || {
                            ListTile::new()
                                .leading(Icon::new(Icons::SWEEP))
                                .title(Text::new("Bajarilganlarni tozalash"))
                                .subtitle(Text::new(move || {
                                    format!("{} ta vazifa", tasks.with(Tasks::done_count))
                                }))
                                .on_tap(move || {
                                    sheet.close();
                                    store.clear_done_with_undo(messenger);
                                })
                        },
                    ),
                ))
            }),
            Divider::new(),
            Padding::new(EdgeInsets::ltrb(16, 8, 16, 4), Text::new("Fayl").label()),
            Show::when(
                move || !tasks.with(Tasks::is_empty),
                move || {
                    ListTile::new()
                        .leading(Icon::new(Icons::DOWNLOAD))
                        .title(Text::new("Faylga saqlash"))
                        .subtitle(Text::new("Barcha vazifalar .txt faylga"))
                        .on_tap(move || {
                            sheet.close();
                            store.export(messenger);
                        })
                },
            ),
            FilePicker::new(
                ListTile::new()
                    .leading(Icon::new(Icons::UPLOAD))
                    .title(Text::new("Fayldan yuklash"))
                    .subtitle(Text::new("Avval saqlangan vazifalarni qo'shish")),
            )
            .accept(".txt,text/plain")
            .semantic_label("Fayldan yuklash")
            .on_picked(move |file| {
                sheet.close();
                store.import(file, messenger);
            }),
            Divider::new(),
            Padding::new(
                EdgeInsets::ltrb(16, 8, 16, 4),
                Text::new("Saralash").label(),
            ),
            Column::new().children(
                Sort::OPTIONS
                    .into_iter()
                    .map(|(value, label)| sort_tile(store.sort, value, label, sheet))
                    .collect::<Vec<_>>(),
            ),
        ))
    });
}

/// Saralash variantlaridan biri: tanlangani belgilanadi.
fn sort_tile(sort: Signal<Sort>, value: Sort, label: &'static str, sheet: DialogRef) -> ListTile {
    let icon = match value {
        Sort::Added => Icons::CHECKLIST,
        Sort::Due => Icons::CALENDAR,
        Sort::Priority => Icons::FLAG,
    };
    ListTile::new()
        .leading(Icon::new(icon))
        .title(Text::new(label))
        .selected(move || sort.get() == value)
        .trailing(Show::when(
            move || sort.get() == value,
            || Icon::new(Icons::CHECK).color(Color::PRIMARY),
        ))
        .on_tap(move || {
            sort.set(value);
            sheet.close();
        })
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
        let (tasks, filter, sort) = (store.tasks, store.filter, store.sort);
        let search = store.search;
        let visible =
            memo(move || search.with(|q| tasks.with(|t| t.query(filter.get(), q, sort.get()))));

        let count =
            move |f: Filter| move || search.with(|q| tasks.with(|t| t.count(f, q))).to_string();
        let mut tabs = TabBar::new(filter);
        for (value, label) in Filter::OPTIONS {
            tabs = tabs.tab(value, label).badge(count(value));
        }

        Card::new().child(
            Column::new().children((
                Padding::new(
                    EdgeInsets::ltrb(18, 16, 18, 12),
                    Column::new().spacing(12).children((
                        Row::new().spacing(8).children((
                            Expanded::new(Text::new("Vazifalar").title()),
                            Show::when(
                                move || sort.get() != Sort::Added,
                                move || {
                                    Chip::new(move || match sort.get() {
                                        Sort::Due => "Muddat bo'yicha",
                                        _ => "Muhimlik bo'yicha",
                                    })
                                    .icon(Icons::SORT)
                                    .dense()
                                },
                            ),
                            Text::new(move || percent(tasks.with(Tasks::progress)))
                                .label()
                                .color(Color::PRIMARY),
                        )),
                        LinearProgress::new(move || tasks.with(Tasks::progress)),
                        TextField::search(search)
                            .hint("Vazifalardan qidirish")
                            .dense()
                            .on_escape(move || search.set(String::new())),
                    )),
                ),
                tabs,
                // Sudrab tartiblash faqat to'liq, saralanmagan ro'yxatda ma'noli.
                ReorderableListView::builder(
                    move || visible.get(),
                    |task: &Task| task.id,
                    move |task| TaskTile { task, store },
                )
                .handle_label("Vazifani ko'chirish")
                .enabled(move || {
                    filter.get() == Filter::All
                        && sort.get() == Sort::Added
                        && search.with(|q| q.trim().is_empty())
                })
                .on_reorder(move |from, to| tasks.update(|t| t.move_task(from, to))),
                Show::when(
                    move || visible.with(Vec::is_empty),
                    move || {
                        Padding::all(
                            28,
                            Text::new(move || {
                                let query = search.with(|q| q.trim().to_owned());
                                match filter.get() {
                                    _ if !query.is_empty() => {
                                        format!("«{query}» bo'yicha hech narsa topilmadi")
                                    }
                                    Filter::Done => "Hali bajarilgan vazifa yo'q".to_owned(),
                                    _ => "Hammasi bajarilgan — barakalla!".to_owned(),
                                }
                            })
                            .caption()
                            .align(TextAlign::Center),
                        )
                    },
                ),
            )),
        )
    }
}

/// 0.0 – 1.0 → `"67%"`.
fn percent(fraction: f32) -> String {
    format!("{}%", (fraction.clamp(0.0, 1.0) * 100.0 + 0.5) as u32)
}

/// Ro'yxatdagi bitta vazifa. Bosilsa — vazifa sahifasi ochiladi.
struct TaskTile {
    task: Task,
    store: Store,
}

impl StatelessWidget for TaskTile {
    fn build(self) -> impl Widget {
        let Task {
            id,
            title,
            done,
            priority,
            due,
            steps,
            repeat,
            ..
        } = self.task;
        let store = self.store;
        let messenger = Messenger::of();
        let nav = Navigator::of();

        let steps = (steps.iter().filter(|s| s.done).count(), steps.len());
        let mut tile = ListTile::new();
        if let Some(meta) = TaskMeta::new(priority, &due, steps, repeat, done) {
            tile = tile.subtitle(meta);
        }
        tile.leading(
            Checkbox::new(done)
                .semantic_label("Bajarildi")
                .on_changed(move |_| store.complete(id, messenger)),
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

/// Vazifa qatori ostidagi belgilar: muhimlik va muddat.
struct TaskMeta {
    priority: Priority,
    due: Option<(String, Due)>,
    /// (bajarilgan, jami) qadamlar.
    steps: (usize, usize),
    repeat: Repeat,
    done: bool,
}

impl TaskMeta {
    /// Ko'rsatadigan narsa bo'lmasa — `None`.
    fn new(
        priority: Priority,
        due: &str,
        steps: (usize, usize),
        repeat: Repeat,
        done: bool,
    ) -> Option<Self> {
        let due = format_date(due).map(|label| (label, Due::of(due, &nur::today())));
        let any =
            priority != Priority::Normal || due.is_some() || steps.1 > 0 || repeat != Repeat::Never;
        any.then_some(Self {
            priority,
            due,
            steps,
            repeat,
            done,
        })
    }
}

impl StatelessWidget for TaskMeta {
    fn build(self) -> impl Widget {
        let mut chips = Vec::new();
        match self.priority {
            Priority::High => chips.push(Chip::new("Muhim").icon(Icons::FLAG).danger().dense()),
            Priority::Low => chips.push(Chip::new("Past").dense()),
            Priority::Normal => {}
        }
        if let Some((date, due)) = self.due {
            let chip = match due {
                _ if self.done => Chip::new(date),
                Due::Overdue(days) => Chip::new(format!("{days} kun kechikdi")).danger(),
                Due::Today => Chip::new("Bugun").primary(),
                Due::Tomorrow => Chip::new("Ertaga"),
                Due::Later(_) | Due::None => Chip::new(date),
            };
            chips.push(chip.icon(Icons::CALENDAR).dense());
        }
        if self.repeat != Repeat::Never {
            chips.push(Chip::new(self.repeat.label()).icon(Icons::REPEAT).dense());
        }
        if let (done, total @ 1..) = self.steps {
            let chip = Chip::new(format!("{done}/{total}")).icon(Icons::CHECKLIST);
            let chip = if done == total { chip.success() } else { chip };
            chips.push(chip.dense());
        }
        Wrap::new().spacing(6).children(chips)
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
        nur::document_title(move || {
            tasks
                .with(|t| t.get(id).map(|t| format!("{} — {APP_TITLE}", t.title)))
                .unwrap_or_else(|| APP_TITLE.to_owned())
        });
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
        let notes = signal(
            tasks.with_untracked(|t| t.get(id).map(|t| t.notes.clone()).unwrap_or_default()),
        );
        let save_notes = move || {
            let text = notes.get_untracked();
            if tasks.with_untracked(|t| t.get(id).is_some_and(|t| t.notes != text.trim())) {
                tasks.update(|t| t.set_notes(id, &text));
            }
        };
        let error = signal(None::<String>);
        let messenger = Messenger::of();
        // Maydonlar ombordagi qiymatni kuzatadi (masalan, takrorlanadigan vazifa
        // bajarilganda muddat o'zi yangilanadi).
        let priority = signal(Priority::Normal);
        let repeat = signal(Repeat::Never);
        let due = signal(String::new());
        effect(move || {
            let Some((p, r, d)) =
                tasks.with(|t| t.get(id).map(|t| (t.priority, t.repeat, t.due.clone())))
            else {
                return;
            };
            priority.set_if_changed(p);
            repeat.set_if_changed(r);
            due.set_if_changed(d);
        });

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
                            .on_changed(move |_| store.complete(id, messenger)),
                    )),
                    Divider::new(),
                    Wrap::new().spacing(16).children((
                        DropdownButton::new(priority)
                            .label("Muhimlik")
                            .items(Priority::OPTIONS)
                            .on_changed(move |p| tasks.update(|t| t.set_priority(id, p))),
                        TextField::date(due)
                            .label("Muddat")
                            .on_changed(move |d| tasks.update(|t| t.set_due(id, &d))),
                        DropdownButton::new(repeat)
                            .label("Takrorlash")
                            .items(Repeat::OPTIONS)
                            .on_changed(move |r| tasks.update(|t| t.set_repeat(id, r))),
                    )),
                    TextField::new(notes)
                        .label("Izoh")
                        .hint("Qo'shimcha ma'lumot, eslatmalar…")
                        .lines(4)
                        .max_length(Tasks::MAX_NOTES)
                        .on_blur(save_notes),
                )),
            ),
            StepList { store, id },
            Text::new("Enter — saqlash, Escape — bekor qilish")
                .caption()
                .align(TextAlign::Center),
        ))
    }
}

/// Vazifa qadamlari: belgilash, o'chirish va yangisini qo'shish.
struct StepList {
    store: Store,
    id: u64,
}

impl StatelessWidget for StepList {
    fn build(self) -> impl Widget {
        let Self { store, id } = self;
        let tasks = store.tasks;
        let steps =
            memo(move || tasks.with(|t| t.get(id).map(|t| t.steps.clone()).unwrap_or_default()));
        let progress = move || {
            steps.with(|s| match s.len() {
                0 => 0.0,
                n => s.iter().filter(|s| s.done).count() as f32 / n as f32,
            })
        };
        let draft = signal(String::new());
        let error = signal(None::<String>);
        let add = move || match tasks.update(|t| t.add_step(id, &draft.get_untracked())) {
            Ok(_) => {
                draft.set(String::new());
                error.set(None);
            }
            Err(e) => error.set(Some(e.to_string())),
        };

        Card::new().child(
            Column::new().children((
                Padding::new(
                    EdgeInsets::ltrb(20, 16, 20, 8),
                    Column::new().spacing(10).children((
                        Row::new().spacing(8).children((
                            Expanded::new(Text::new("Qadamlar").title()),
                            Text::new(move || {
                                steps.with(|s| {
                                    let done = s.iter().filter(|s| s.done).count();
                                    if s.is_empty() {
                                        String::new()
                                    } else {
                                        format!("{done}/{}", s.len())
                                    }
                                })
                            })
                            .label()
                            .color(Color::PRIMARY),
                        )),
                        Show::when(
                            move || steps.with(|s| !s.is_empty()),
                            move || LinearProgress::new(progress),
                        ),
                    )),
                ),
                ReorderableListView::builder(
                    move || steps.get(),
                    |step: &Step| u64::from(step.id),
                    move |step: Step| {
                        let step_id = step.id;
                        ListTile::new()
                            .leading(
                                Checkbox::new(step.done)
                                    .semantic_label("Qadam bajarildi")
                                    .on_changed(move |_| {
                                        tasks.update(|t| t.toggle_step(id, step_id))
                                    }),
                            )
                            .title(Text::new(step.title).strikethrough(step.done))
                            .trailing(
                                IconButton::new(Icons::CLOSE)
                                    .tooltip("Qadamni o'chirish")
                                    .on_pressed(move || {
                                        tasks.update(|t| t.remove_step(id, step_id))
                                    }),
                            )
                    },
                )
                .handle_label("Qadamni ko'chirish")
                .on_reorder(move |from, to| tasks.update(|t| t.move_step(id, from, to))),
                Padding::new(
                    EdgeInsets::ltrb(16, 8, 16, 16),
                    TextField::new(draft)
                        .hint("Yangi qadam qo'shish")
                        .prefix_icon(Icons::ADD)
                        .dense()
                        .max_length(Tasks::MAX_TITLE)
                        .error(move || error.get())
                        .on_changed(move |_| error.set(None))
                        .on_submitted(move |_| add()),
                ),
            )),
        )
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

// ───────────────────────── Statistika ─────────────────────────

struct StatsPage {
    store: Store,
}

impl StatelessWidget for StatsPage {
    fn build(self) -> impl Widget {
        let store = self.store;
        let tasks = store.tasks;
        nur::document_title(|| format!("Statistika — {APP_TITLE}"));
        page(
            AppBar::new().title(Text::new("Statistika")),
            Tabs::new()
                .tab_icon(Icons::CHART, "Umumiy", Overview { store })
                .tab_icon(
                    Icons::CIRCLE,
                    move || format!("Faol ({})", tasks.with(Tasks::active_count)),
                    TaskList {
                        store,
                        filter: Filter::Active,
                    },
                )
                .tab_icon(
                    Icons::CHECK_CIRCLE,
                    move || format!("Bajarilgan ({})", tasks.with(Tasks::done_count)),
                    TaskList {
                        store,
                        filter: Filter::Done,
                    },
                ),
        )
    }
}

/// Umumiy ko'rsatkichlar.
struct Overview {
    store: Store,
}

impl StatelessWidget for Overview {
    fn build(self) -> impl Widget {
        let tasks = self.store.tasks;
        let today = nur::today();
        let overdue = {
            let today = today.clone();
            memo(move || tasks.with(|t| t.overdue_count(&today)))
        };
        let stat = |label: &'static str, value: Box<dyn Fn() -> usize>, color: Color| {
            Expanded::new(
                Card::new().padding(EdgeInsets::all(16)).child(
                    Column::new().spacing(4).children((
                        Text::new(move || value().to_string())
                            .headline()
                            .color(color),
                        Text::new(label).caption(),
                    )),
                ),
            )
        };
        Column::new().spacing(16).children((
            Card::new().padding(EdgeInsets::all(20)).child(
                Column::new().spacing(12).children((
                    Row::new().spacing(12).children((
                        Expanded::new(Text::new("Bajarilganlik").title()),
                        Text::new(move || percent(tasks.with(Tasks::progress)))
                            .display()
                            .color(Color::PRIMARY),
                    )),
                    LinearProgress::new(move || tasks.with(Tasks::progress)),
                    Text::new(move || {
                        tasks.with(|t| match (t.len(), t.active_count()) {
                            (0, _) => "Hali vazifa qo'shilmagan".to_owned(),
                            (_, 0) => "Hamma vazifalar bajarilgan — ajoyib!".to_owned(),
                            (_, n) => format!("Yana {n} ta vazifa qoldi"),
                        })
                    })
                    .caption(),
                )),
            ),
            Row::new()
                .spacing(12)
                .cross_axis(CrossAxisAlignment::Stretch)
                .children((
                    stat(
                        "Jami",
                        Box::new(move || tasks.with(Tasks::len)),
                        Color::TEXT,
                    ),
                    stat(
                        "Faol",
                        Box::new(move || tasks.with(Tasks::active_count)),
                        Color::PRIMARY,
                    ),
                    stat(
                        "Bajarilgan",
                        Box::new(move || tasks.with(Tasks::done_count)),
                        Color::SUCCESS,
                    ),
                )),
            WeekChart { tasks, today },
            Show::when(
                move || overdue.get() > 0,
                move || {
                    Card::new().padding(EdgeInsets::all(16)).child(
                        Row::new().spacing(12).children((
                            Icon::new(Icons::WARNING).color(Color::ERROR),
                            Expanded::new(
                                Text::new(move || {
                                    format!("{} ta vazifaning muddati o'tgan", overdue.get())
                                })
                                .label(),
                            ),
                        )),
                    )
                },
            ),
        ))
    }
}

/// So'nggi 7 kunda nechta vazifa bajarilgani.
struct WeekChart {
    tasks: Signal<Tasks>,
    today: String,
}

impl StatelessWidget for WeekChart {
    fn build(self) -> impl Widget {
        const DAYS: [&str; 7] = [
            "dushanba",
            "seshanba",
            "chorshanba",
            "payshanba",
            "juma",
            "shanba",
            "yakshanba",
        ];
        let Self { tasks, today } = self;
        let week = {
            let today = today.clone();
            memo(move || tasks.with(|t| t.completed_last(&today, 7)))
        };
        let total = move || week.with(|w| w.iter().map(|(_, n)| n).sum::<u32>());
        let chart = BarChart::new(move || {
            week.get()
                .into_iter()
                .map(|(day, count)| {
                    let wd = weekday(&day).unwrap_or(0);
                    let date = format_date(&day).unwrap_or_default();
                    Bar::new(WEEKDAYS[wd], count)
                        .detail(format!("{date}, {}", DAYS[wd]))
                        .highlight(day == today)
                })
                .collect()
        })
        .semantic_label("So'nggi 7 kunda bajarilgan vazifalar")
        .value_text(|n| format!("{n} ta"));

        Card::new().padding(EdgeInsets::all(20)).child(
            Column::new().spacing(4).children((
                Row::new().spacing(12).children((
                    Expanded::new(Text::new("So'nggi 7 kun").title()),
                    Text::new(move || format!("{} ta bajarildi", total())).label(),
                )),
                Text::new(move || match total() {
                    0 => "Bu hafta hali hech narsa bajarilmagan".to_owned(),
                    _ => week.with(|w| {
                        let (day, _) = w
                            .iter()
                            .rev()
                            .max_by_key(|(_, n)| *n)
                            .cloned()
                            .unwrap_or_default();
                        let wd = weekday(&day).unwrap_or(0);
                        format!("Eng faol kun — {}", DAYS[wd])
                    }),
                })
                .caption(),
                chart,
            )),
        )
    }
}

/// Filtr bo'yicha vazifalar ro'yxati (bosilsa — vazifa sahifasi).
struct TaskList {
    store: Store,
    filter: Filter,
}

impl StatelessWidget for TaskList {
    fn build(self) -> impl Widget {
        let Self { store, filter } = self;
        let tasks = store.tasks;
        let items = memo(move || tasks.with(|t| t.visible(filter)));
        let nav = Navigator::of();
        Card::new().child(Column::new().children((
            ListView::builder(
                move || items.get(),
                |task: &Task| task.id,
                move |task: Task| {
                    let id = task.id;
                    ListTile::new()
                        .leading(
                            Icon::new(if task.done {
                                Icons::CHECK_CIRCLE
                            } else {
                                Icons::CIRCLE
                            })
                            .color(if task.done {
                                Color::SUCCESS
                            } else {
                                Color::MUTED
                            }),
                        )
                        .title(Text::new(task.title))
                        .trailing(Icon::new(Icons::CHEVRON_RIGHT).size(20).color(Color::MUTED))
                        .on_tap(move || {
                            nav.push_named(&format!("/vazifa/{id}"));
                        })
                },
            ),
            Show::when(
                move || items.with(Vec::is_empty),
                move || {
                    Padding::all(
                        28,
                        Text::new(match filter {
                            Filter::Done => "Hali bajarilgan vazifa yo'q",
                            _ => "Faol vazifa yo'q",
                        })
                        .caption()
                        .align(TextAlign::Center),
                    )
                },
            ),
        )))
    }
}
