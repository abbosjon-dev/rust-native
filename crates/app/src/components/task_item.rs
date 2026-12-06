use dioxus::prelude::*;
use vazifa_core::{Task, TaskList};

#[component]
pub fn TaskItem(task: Task, tasks: Signal<TaskList>) -> Element {
    let id = task.id;
    let mut editing = use_signal(|| false);
    let mut draft = use_signal(|| task.title.clone());

    let mut commit = move || {
        let title = draft.read().clone();
        // Bo'sh nom — vazifani o'chirish deb tushuniladi (TodoMVC odati)
        if title.trim().is_empty() {
            let _ = tasks.write().remove(id);
        } else if tasks.write().rename(id, &title).is_err() {
            if let Some(t) = tasks.read().get(id) {
                draft.set(t.title.clone());
            }
        }
        editing.set(false);
    };

    let title = task.title.clone();
    rsx! {
        li { class: if task.done { "task done" } else { "task" },
            input {
                r#type: "checkbox",
                class: "check",
                checked: task.done,
                aria_label: "Bajarildi",
                onchange: move |_| {
                    let _ = tasks.write().toggle(id);
                },
            }
            if editing() {
                input {
                    class: "edit-input",
                    value: "{draft}",
                    onmounted: move |e| async move {
                        let _ = e.set_focus(true).await;
                    },
                    oninput: move |e| draft.set(e.value()),
                    onblur: move |_| commit(),
                    onkeydown: move |e| match e.key() {
                        Key::Enter => commit(),
                        Key::Escape => {
                            draft.set(title.clone());
                            editing.set(false);
                        }
                        _ => {}
                    },
                }
            } else {
                span {
                    class: "title",
                    title: "Tahrirlash uchun ikki marta bosing",
                    ondoubleclick: move |_| editing.set(true),
                    "{task.title}"
                }
            }
            button {
                class: "remove",
                aria_label: "O'chirish",
                onclick: move |_| {
                    let _ = tasks.write().remove(id);
                },
                "×"
            }
        }
    }
}
