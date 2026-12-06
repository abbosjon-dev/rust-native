use dioxus::prelude::*;
use vazifa_core::TaskList;

#[component]
pub fn NewTask(tasks: Signal<TaskList>) -> Element {
    let mut draft = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);

    let mut submit = move || {
        let result = tasks.write().add(&draft.read());
        match result {
            Ok(_) => {
                draft.set(String::new());
                error.set(None);
            }
            Err(e) => error.set(Some(e.to_string())),
        }
    };

    let all_done = tasks.read().all_done();
    let has_tasks = !tasks.read().is_empty();

    rsx! {
        div { class: "new-task",
            if has_tasks {
                button {
                    class: if all_done { "toggle-all on" } else { "toggle-all" },
                    title: "Hammasini belgilash",
                    aria_label: "Hammasini belgilash",
                    onclick: move |_| tasks.write().toggle_all(),
                    "✓"
                }
            }
            input {
                class: "new-input",
                placeholder: "Nima qilish kerak?",
                autofocus: true,
                maxlength: TaskList::MAX_TITLE_LEN as i64,
                value: "{draft}",
                oninput: move |e| {
                    draft.set(e.value());
                    error.set(None);
                },
                onkeydown: move |e| {
                    if e.key() == Key::Enter {
                        submit();
                    }
                },
            }
            button { class: "add-btn", onclick: move |_| submit(), "Qo'shish" }
        }
        if let Some(msg) = error() {
            p { class: "error", role: "alert", "{msg}" }
        }
    }
}
