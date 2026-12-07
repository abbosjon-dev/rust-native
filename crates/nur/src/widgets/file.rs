//! Fayl tanlash: istalgan widgetni bosilganda fayl oynasini ochadigan qiladi.
//!
//! ```ignore
//! FilePicker::new(TonalButton::new("Import"))   // yoki ListTile, Card...
//!     .accept(".txt,text/plain")
//!     .on_picked(|file| import(&file.text))
//! ```
//!
//! Ichida ko'rinmas `<input type=file>` bor: klaviaturada Tab bilan unga kelib,
//! Enter/Space bilan ochish mumkin; fokus halqasi tashqi widgetda ko'rinadi.

use super::{Child, lazy};
use crate::view::{View, Widget, el};

/// Tanlangan fayl: nomi va matni (UTF-8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickedFile {
    pub name: String,
    pub text: String,
}

pub struct FilePicker {
    child: Child,
    accept: Option<String>,
    label: Option<String>,
    on_picked: Option<Box<dyn FnMut(PickedFile)>>,
}

impl FilePicker {
    pub fn new(child: impl Widget + 'static) -> Self {
        Self {
            child: lazy(child),
            accept: None,
            label: None,
            on_picked: None,
        }
    }

    /// Ruxsat etilgan turlar: `".txt,text/plain"`.
    pub fn accept(mut self, accept: &str) -> Self {
        self.accept = Some(accept.to_owned());
        self
    }

    /// Ekran o'quvchilar uchun nom (standart: ichki widget matni).
    pub fn semantic_label(mut self, label: &str) -> Self {
        self.label = Some(label.to_owned());
        self
    }

    pub fn on_picked(mut self, f: impl FnMut(PickedFile) + 'static) -> Self {
        self.on_picked = Some(Box::new(f));
        self
    }
}

impl Widget for FilePicker {
    fn into_view(self) -> View {
        let mut on_picked = self.on_picked;
        let mut input = el("input")
            .attr("type", "file")
            .class("nur-file__input")
            .on("change", move |e| {
                if let Some(f) = on_picked.as_mut() {
                    f(PickedFile {
                        name: e.key.clone(),
                        text: e.value.clone(),
                    });
                }
            });
        if let Some(accept) = self.accept {
            input = input.attr("accept", accept);
        }
        if let Some(label) = self.label {
            input = input.aria_label(label);
        }
        el("label")
            .class("nur-file")
            .child(input)
            .child((self.child)())
            .into_view()
    }
}
