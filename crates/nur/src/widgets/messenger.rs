//! Qisqa xabarlar (SnackBar) — Flutter'dagi `ScaffoldMessenger`.
//!
//! ```ignore
//! let messenger = Messenger::of();
//! messenger.show(
//!     SnackBar::new("Vazifa o'chirildi").action("Qaytarish", move || restore()),
//! );
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use super::button::TextButton;
use crate::events::timeout;
use crate::flow::each;
use crate::reactive::{Signal, provide_context, signal, use_context};
use crate::view::{View, Widget, el, text};

type Action = Rc<RefCell<dyn FnMut()>>;

/// Ekran pastida qisqa vaqt ko'rinadigan xabar.
#[derive(Clone)]
pub struct SnackBar {
    message: String,
    action: Option<(String, Action)>,
    duration_ms: u32,
}

impl SnackBar {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            action: None,
            duration_ms: 4000,
        }
    }

    /// Xabardagi tugma (masalan, "Qaytarish").
    pub fn action(mut self, label: &str, f: impl FnMut() + 'static) -> Self {
        self.action = Some((label.to_owned(), Rc::new(RefCell::new(f))));
        self
    }

    /// Ko'rinish vaqti (ms).
    pub fn duration(mut self, ms: u32) -> Self {
        self.duration_ms = ms;
        self
    }
}

struct Shown {
    id: u64,
    bar: SnackBar,
}

/// Xabarlarni ko'rsatuvchi xizmat. `nur::mount` uni avtomatik o'rnatadi va
/// ilova ustidagi qatlamda ekranga chiqaradi.
#[derive(Clone, Copy)]
pub struct Messenger {
    shown: Signal<Option<Shown>>,
    seq: Signal<u64>,
}

impl Messenger {
    pub(crate) fn install() {
        provide_context(Messenger {
            shown: signal(None),
            seq: signal(0),
        });
    }

    /// Joriy ilovaning messenger'i.
    pub fn of() -> Messenger {
        Self::try_of().expect(
            "nur: Messenger topilmadi — ilova nur::mount/start! orqali ishga tushirilganmi?",
        )
    }

    pub fn try_of() -> Option<Messenger> {
        use_context::<Messenger>()
    }

    /// Xabarni ko'rsatadi (oldingisini almashtiradi).
    pub fn show(&self, bar: SnackBar) {
        let id = self.seq.update(|s| {
            *s += 1;
            *s
        });
        let ms = bar.duration_ms;
        self.shown.set(Some(Shown { id, bar }));
        let this = *self;
        timeout(ms, move || this.hide_id(id));
    }

    pub fn hide(&self) {
        self.shown.set(None);
    }

    fn hide_id(&self, id: u64) {
        if self.shown.with_untracked(|s| s.as_ref().map(|s| s.id)) == Some(id) {
            self.hide();
        }
    }

    pub(crate) fn host(self) -> View {
        let shown = self.shown;
        each(
            move || shown.with(|s| s.iter().map(|s| s.id).collect::<Vec<_>>()),
            |id| *id,
            move |id| {
                let bar = shown
                    .with_untracked(|s| s.as_ref().filter(|s| s.id == id).map(|s| s.bar.clone()));
                let mut root = el("div").class("nur-snackbar").attr("role", "status");
                if let Some(bar) = bar {
                    root = root.child(
                        el("span")
                            .class("nur-snackbar__text")
                            .child(text(bar.message)),
                    );
                    if let Some((label, action)) = bar.action {
                        root = root.child(TextButton::new(label).on_pressed(move || {
                            self.hide();
                            (action.borrow_mut())();
                        }));
                    }
                }
                root
            },
        )
    }
}

impl Widget for Messenger {
    fn into_view(self) -> View {
        self.host()
    }
}
