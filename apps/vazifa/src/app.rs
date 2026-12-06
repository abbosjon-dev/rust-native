//! Ilova ko'rinishi — Nur uslubida.

use nur::prelude::*;

use crate::model::{Filter, Task, Tasks};

const STORAGE_KEY: &str = "vazifa";

pub fn app() -> El {
    let tasks = signal(load());
    let filter = signal(Filter::All);

    // Har o'zgarishda avtomatik saqlash.
    effect(move || tasks.with(|t| nur::storage::set(STORAGE_KEY, &t.serialize())));

    col()
        .gap(24)
        .max_width(640)
        .center_x()
        .pad_xy(16, 48)
        .child(header())
        .child(card().child(composer(tasks)).child(show(
            move || tasks.with(|t| !t.is_empty()),
            move || {
                col()
                    .child(task_list(tasks, filter))
                    .child(toolbar(tasks, filter))
            },
            || {
                empty_state(
                    "Hozircha vazifa yo'q",
                    "Yuqoriga birinchi vazifangizni yozing",
                )
            },
        )))
        .child(
            muted("Tahrirlash uchun nomni ikki marta bosing · Nur UI · Rust → WebAssembly")
                .text_center(),
        )
}

fn load() -> Tasks {
    nur::storage::get(STORAGE_KEY)
        .and_then(|s| Tasks::parse(&s))
        .unwrap_or_default()
}

fn header() -> El {
    col()
        .gap(6)
        .align_center()
        .child(h1("Vazifa").style("color", "var(--nur-accent)"))
        .child(muted("O'zimizning UI tizimimiz — Nur"))
}

/// Yangi vazifa qo'shish qatori.
fn composer(tasks: Signal<Tasks>) -> El {
    let draft = signal(String::new());
    let error = signal(None::<String>);

    let submit = move || {
        let result = Tasks::validate(&draft.get_untracked()).map(str::to_owned);
        match result {
            Ok(title) => {
                let _ = tasks.update(|t| t.add(&title));
                draft.set(String::new());
                error.set(None);
            }
            Err(e) => error.set(Some(e.to_string())),
        }
    };

    col()
        .child(
            row()
                .gap(8)
                .pad(12)
                .border_bottom()
                .child(when(
                    move || tasks.with(|t| !t.is_empty()),
                    move || {
                        button("✓")
                            .ghost()
                            .icon()
                            .aria_label("Hammasini belgilash")
                            .title("Hammasini belgilash")
                            .style("color", move || {
                                if tasks.with(Tasks::all_done) {
                                    "var(--nur-success)"
                                } else {
                                    "var(--nur-muted)"
                                }
                            })
                            .on_click(move || tasks.update(Tasks::toggle_all))
                    },
                ))
                .child(
                    text_input(draft)
                        .placeholder("Nima qilish kerak?")
                        .aria_label("Yangi vazifa")
                        .attr("maxlength", Tasks::MAX_TITLE.to_string())
                        .focused()
                        .on_input(move |_| error.set(None))
                        .on_enter(submit),
                )
                .child(button("Qo'shish").primary().on_click(submit)),
        )
        .child(when(
            move || error.with(Option::is_some),
            move || alert(move || error.get().unwrap_or_default()),
        ))
}

fn task_list(tasks: Signal<Tasks>, filter: Signal<Filter>) -> El {
    let visible = memo(move || tasks.with(|t| t.visible(filter.get())));

    el("ul")
        .style("list-style", "none")
        .style("margin", "0")
        .style("padding", "0")
        .child(each(
            move || visible.get(),
            |t: &Task| t.id,
            move |t| task_row(t, tasks),
        ))
        .child(when(
            move || visible.with(Vec::is_empty),
            || {
                el("li")
                    .class("nur-empty")
                    .child(muted("Bu bo'limda vazifa yo'q"))
            },
        ))
}

fn task_row(task: Task, tasks: Signal<Tasks>) -> El {
    let id = task.id;
    let editing = signal(false);
    let draft = signal(task.title.clone());
    let original = task.title.clone();

    let restore = original.clone();
    let commit = move || {
        if !editing.get_untracked() {
            return; // Enter va blur ikkalasi kelsa — bir marta
        }
        editing.set(false);
        let title = draft.get_untracked();
        if title.trim().is_empty() {
            tasks.update(|t| t.remove(id));
        } else if tasks.update(|t| t.rename(id, &title)).is_err() {
            draft.set(restore.clone());
        }
    };
    let cancel = move || {
        draft.set(original.clone());
        editing.set(false);
    };

    let title = task.title.clone();
    let done = task.done;

    el("li")
        .class("nur-row")
        .gap(12)
        .pad_xy(16, 10)
        .border_bottom()
        .style("min-height", "56px")
        .child(checkbox(done).aria_label("Bajarildi").on_toggle(move |_| {
            tasks.update(|t| t.toggle(id));
        }))
        .child(show(
            move || editing.get(),
            move || {
                text_input(draft)
                    .aria_label("Vazifani tahrirlash")
                    .focused()
                    .on_enter(commit.clone())
                    .on_escape(cancel.clone())
                    .on_blur(commit.clone())
            },
            move || {
                span(title.clone())
                    .grow()
                    .title("Tahrirlash uchun ikki marta bosing")
                    .style("overflow-wrap", "anywhere")
                    .style("cursor", "text")
                    .style(
                        "text-decoration",
                        if done { "line-through" } else { "none" },
                    )
                    .style("color", if done { "var(--nur-muted)" } else { "inherit" })
                    .on_dblclick(move || editing.set(true))
            },
        ))
        .child(
            button("×")
                .ghost()
                .icon()
                .small()
                .danger()
                .aria_label("O'chirish")
                .on_click(move || {
                    tasks.update(|t| t.remove(id));
                }),
        )
}

fn toolbar(tasks: Signal<Tasks>, filter: Signal<Filter>) -> El {
    row()
        .gap(8)
        .wrap()
        .justify_between()
        .pad_xy(12, 10)
        .child(muted(move || {
            format!("{} ta faol", tasks.with(Tasks::active_count))
        }))
        .child(segmented(&Filter::OPTIONS, filter).full_on_mobile())
        .child(
            button(move || format!("Tozalash ({})", tasks.with(Tasks::done_count)))
                .ghost()
                .small()
                .disabled(move || tasks.with(|t| t.done_count() == 0))
                .on_click(move || {
                    tasks.update(Tasks::clear_done);
                }),
        )
}
