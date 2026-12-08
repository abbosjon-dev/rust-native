//! # Nur — Rust uchun o'zimizning UI tizimimiz
//!
//! 0 dan yozilgan, tashqi bog'liqliksiz, Flutter uslubidagi widget tizimi:
//!
//! ```ignore
//! use nur::prelude::*;
//!
//! fn app() -> impl Widget {
//!     let count = signal(0);
//!
//!     Scaffold::new()
//!         .app_bar(AppBar::new().title(Text::new("Hisoblagich")))
//!         .body(Center::new(
//!             Column::new().spacing(16).children((
//!                 Text::new(move || count.get()).display(),
//!                 FilledButton::new("Qo'shish")
//!                     .icon(Icons::ADD)
//!                     .on_pressed(move || count.update(|n| *n += 1)),
//!             )),
//!         ))
//! }
//!
//! nur::start!(app);
//! ```
//!
//! | Qatlam | Modul |
//! |---|---|
//! | Widgetlar | [`widgets`] — `App`, `Navigator`, `Scaffold`, `Column`, `Text`, `AlertDialog`... |
//! | Mavzu | [`theme`] — ranglar, yorug'/qorong'i rejim |
//! | Reaktivlik | [`reactive`] — `signal`, `effect`, `memo`, context |
//! | Platforma | [`backend`] — `web` (WASM) va [`mock`] (test/SSR) |

pub mod backend;
pub mod events;
mod flow;
pub mod mock;
pub mod reactive;
pub mod theme;
mod view;
#[cfg(target_arch = "wasm32")]
pub mod web;
pub mod widgets;

pub use events::timeout;
pub use flow::{dynamic, each, show, when};
pub use reactive::{
    Memo, Owner, Signal, batch, dispose, effect, memo, on_cleanup, provide_context, scope, signal,
    untrack, use_context,
};
pub use theme::{Theme, ThemeMode};
pub use view::{BoolProp, El, IntoBool, IntoProp, Prop, StatelessWidget, View, Widget, el, text};

/// Bitta `use nur::prelude::*;` — hamma kerakli narsa.
pub mod prelude {
    pub use crate::events::Event;
    pub use crate::widgets::*;
    pub use crate::{
        El, Memo, Signal, StatelessWidget, ThemeMode, View, Widget, batch, effect, el, memo,
        provide_context, signal, timeout, untrack, use_context,
    };
}

use backend::LogLevel;

/// Ilovani `selector` elementi ichiga o'rnatadi (standart mavzu bilan).
pub fn mount<V: Widget>(selector: &str, app: impl FnOnce() -> V) -> Option<Owner> {
    mount_with_theme(selector, &Theme::default(), app)
}

/// Ilovani berilgan mavzu bilan o'rnatadi. Ildiz owner'ni qaytaradi.
pub fn mount_with_theme<V: Widget>(
    selector: &str,
    theme: &Theme,
    app: impl FnOnce() -> V,
) -> Option<Owner> {
    let b = backend::current();
    b.add_stylesheet(&theme.css());
    let Some(root) = b.query(selector) else {
        b.log(
            LogLevel::Error,
            &format!("nur: '{selector}' elementi topilmadi"),
        );
        return None;
    };
    let (owner, view) = reactive::scope_in(None, || {
        let mode = signal(ThemeMode::System);
        provide_context(widgets::RootTheme(mode));
        widgets::Messenger::install();
        widgets::Dialogs::install();
        let content = app().into_view();
        let dialogs = widgets::Dialogs::of();
        // Ilova + ustki qatlamlar (xabarlar, dialoglar) bitta mavzu ildizi ichida.
        el("div")
            .class("nur-root")
            .attr("data-theme", move || mode.get().as_str())
            .child(
                el("div")
                    .class("nur-root__app")
                    .bool_prop("inert", move || dialogs.any_open())
                    .child(content),
            )
            .child(widgets::Messenger::of().host())
            .child(dialogs.host())
            .into_view()
    });
    reactive::set_root(Some(owner));
    b.append_child(root, view.node());
    Some(owner)
}

/// Doimiy kalit-qiymat ombori (web'da `localStorage`).
pub mod storage {
    pub fn get(key: &str) -> Option<String> {
        crate::backend::current().storage_get(key)
    }

    pub fn set(key: &str, value: &str) {
        crate::backend::current().storage_set(key, value)
    }
}

/// Konsolga yozadi (web'da brauzer konsoli).
/// Foydalanuvchining mahalliy sanasi `"YYYY-MM-DD"` ko'rinishida.
pub fn today() -> String {
    backend::current().today()
}

thread_local! {
    static TITLE: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// Hujjat (oyna) sarlavhasini o'rnatadi.
pub fn set_title(title: &str) {
    TITLE.with(|t| *t.borrow_mut() = title.to_owned());
    backend::current().set_title(title);
}

/// Sarlavhani hisoblanadigan qiymatga bog'laydi: signal o'zgarsa yangilanadi,
/// joriy egasi (masalan, sahifa) yo'qolganda oldingi sarlavha qaytadi.
///
/// ```ignore
/// nur::document_title(move || format!("{} — Vazifa", title.get()));
/// ```
pub fn document_title(f: impl Fn() -> String + 'static) {
    let prev = TITLE.with(|t| t.borrow().clone());
    reactive::effect(move || set_title(&f()));
    reactive::on_cleanup(move || {
        if !prev.is_empty() {
            set_title(&prev);
        }
    });
}

/// Matnni fayl sifatida saqlash/yuklab olish uchun beradi.
pub fn save_file(name: &str, mime: &str, content: &str) {
    backend::current().save_file(name, mime, content);
}

pub fn log(message: &str) {
    backend::current().log(LogLevel::Info, message);
}

/// Ilovaning kirish nuqtasi. WebAssembly'da `nur_start` funksiyasini eksport qiladi.
///
/// ```ignore
/// nur::start!(app);                          // #app ichiga, standart mavzu
/// nur::start!(app, theme = my_theme());       // o'z mavzungiz bilan
/// ```
#[macro_export]
macro_rules! start {
    ($app:expr) => {
        $crate::start!($app, theme = $crate::Theme::default());
    };
    ($app:expr, theme = $theme:expr) => {
        #[cfg(target_arch = "wasm32")]
        #[unsafe(no_mangle)]
        pub extern "C" fn nur_start() {
            $crate::web::start("#app", &$theme, $app);
        }
    };
}
