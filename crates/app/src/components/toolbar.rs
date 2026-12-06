use dioxus::prelude::*;
use vazifa_core::{Filter, TaskList};

#[component]
pub fn Toolbar(tasks: Signal<TaskList>, filter: Signal<Filter>) -> Element {
    let active = tasks.read().active_count();
    let completed = tasks.read().completed_count();

    rsx! {
        footer { class: "toolbar",
            span { class: "count", "{active} ta faol" }
            nav { class: "filters",
                for f in Filter::ALL {
                    button {
                        key: "{f.label()}",
                        class: if filter() == f { "filter selected" } else { "filter" },
                        onclick: move |_| filter.set(f),
                        "{f.label()}"
                    }
                }
            }
            button {
                class: "clear",
                disabled: completed == 0,
                onclick: move |_| {
                    tasks.write().clear_completed();
                },
                "Tozalash ({completed})"
            }
        }
    }
}
