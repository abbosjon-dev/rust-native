//! Vazifa — bitta Rust kod bazasidan 6 platforma:
//! Web (WASM), Windows, macOS, Linux, Android, iOS.

mod components;
mod storage;

use components::{NewTask, TaskItem, Toolbar};
use dioxus::prelude::*;
use vazifa_core::Filter;

const MAIN_CSS: Asset = asset!("/assets/main.css");

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let tasks = use_signal(storage::load);
    let filter = use_signal(Filter::default);

    // Holat har o'zgarganda avtomatik saqlanadi
    use_effect(move || storage::save(&tasks.read()));

    let visible: Vec<_> = tasks.read().filtered(filter()).cloned().collect();
    let is_empty = tasks.read().is_empty();

    rsx! {
        document::Meta {
            name: "viewport",
            content: "width=device-width, initial-scale=1, viewport-fit=cover",
        }
        document::Stylesheet { href: MAIN_CSS }
        main { class: "app",
            header {
                h1 { "Vazifa" }
                p { class: "subtitle", "Rust · {platform_name()}" }
            }
            section { class: "card",
                NewTask { tasks }
                if !is_empty {
                    ul { class: "list",
                        for task in visible {
                            TaskItem { key: "{task.id.0}", task, tasks }
                        }
                    }
                    Toolbar { tasks, filter }
                } else {
                    p { class: "empty", "Hozircha vazifa yo'q. Birinchisini qo'shing!" }
                }
            }
        }
    }
}

fn platform_name() -> &'static str {
    if cfg!(target_arch = "wasm32") {
        "Web"
    } else if cfg!(target_os = "android") {
        "Android"
    } else if cfg!(target_os = "ios") {
        "iOS"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else if cfg!(target_os = "windows") {
        "Windows"
    } else {
        "Linux"
    }
}
