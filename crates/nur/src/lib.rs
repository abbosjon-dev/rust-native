//! # Nur — Rust uchun o'zimizning UI tizimimiz
//!
//! 0 dan yozilgan, tashqi bog'liqliksiz UI framework:
//!
//! | Qatlam | Modul | Vazifasi |
//! |---|---|---|
//! | Reaktivlik | [`reactive`] | signal, effect, memo, egalik daraxti |
//! | Ko'rinish | [`El`], [`text`], [`show`], [`each`] | builder uslubi, shart, ro'yxat |
//! | Komponentlar | [`ui`], [`theme`] | tugma, maydon, karta, mavzu |
//! | Platforma | [`backend`] | DOM/OS abstraksiyasi |
//! | Web | `web` | WebAssembly + `js/nur.js` ko'prik |
//! | Test/SSR | [`mock`] | xotiradagi DOM |
//!
//! ```ignore
//! use nur::prelude::*;
//!
//! fn app() -> El {
//!     let count = signal(0);
//!     col().gap(12)
//!         .child(h1(move || format!("Hisob: {}", count.get())))
//!         .child(button("+1").primary().on_click(move || count.update(|n| *n += 1)))
//! }
//!
//! nur::start!(app);
//! ```

pub mod backend;
pub mod events;
mod flow;
pub mod mock;
pub mod reactive;
pub mod theme;
pub mod ui;
mod view;
#[cfg(target_arch = "wasm32")]
pub mod web;

pub use flow::{each, show, when};
pub use reactive::{
    Memo, Owner, Signal, batch, dispose, effect, memo, on_cleanup, scope, signal, untrack,
};
pub use theme::Theme;
pub use view::{BoolProp, El, IntoBool, IntoProp, IntoView, Prop, View, el, text};

/// Bitta `use nur::prelude::*;` — hamma kerakli narsa.
pub mod prelude {
    pub use crate::events::Event;
    pub use crate::ui::*;
    pub use crate::{
        El, IntoView, Memo, Signal, View, batch, each, effect, el, memo, on_cleanup, show, signal,
        text, untrack, when,
    };
}

use backend::LogLevel;

/// Ilovani `selector` elementi ichiga o'rnatadi (standart mavzu bilan).
pub fn mount<V: IntoView>(selector: &str, app: impl FnOnce() -> V) -> Option<Owner> {
    mount_with_theme(selector, &Theme::default(), app)
}

/// Ilovani berilgan mavzu bilan o'rnatadi. Ildiz owner'ni qaytaradi.
pub fn mount_with_theme<V: IntoView>(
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
    let (owner, view) = reactive::scope_in(None, || app().into_view());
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
