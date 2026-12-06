//! Tugmalar.

use super::icon::{Icon, IconData, IntoIcon};
use crate::view::{BoolProp, El, IntoBool, IntoProp, Prop, View, Widget, el, text};

type Handler = Box<dyn FnMut()>;

/// Barcha matnli tugmalar uchun umumiy asos.
struct ButtonCore {
    variant: &'static str,
    label: Prop,
    icon: Option<IconData>,
    on_pressed: Option<Handler>,
    enabled: Option<BoolProp>,
    tooltip: Option<String>,
    large: bool,
}

fn apply_common(
    mut root: El,
    on_pressed: Option<Handler>,
    enabled: Option<BoolProp>,
    tooltip: Option<String>,
) -> El {
    if let Some(t) = tooltip {
        root = root.title(t.as_str()).aria_label(t);
    }
    match (enabled, on_pressed.is_some()) {
        // Ishlovchisiz tugma — Flutter'dagidek o'chirilgan holatda.
        (_, false) => root = root.disabled(true),
        (Some(e), true) => root = root.disabled(!e),
        (None, true) => {}
    }
    if let Some(f) = on_pressed {
        root = root.on_click(f);
    }
    root
}

impl ButtonCore {
    fn build(self) -> View {
        let mut root = el("button")
            .attr("type", "button")
            .class("nur-btn")
            .class(self.variant);
        if self.large {
            root = root.class("nur-btn--lg");
        }
        if let Some(icon) = self.icon {
            root = root.child(Icon::new(icon));
        }
        root = root.child(el("span").child(text(self.label)));
        apply_common(root, self.on_pressed, self.enabled, self.tooltip).into_view()
    }
}

macro_rules! text_button {
    ($(#[$doc:meta])* $name:ident, $class:literal) => {
        $(#[$doc])*
        pub struct $name(ButtonCore);

        impl $name {
            pub fn new(label: impl IntoProp) -> Self {
                Self(ButtonCore {
                    variant: $class,
                    label: label.into_prop(),
                    icon: None,
                    on_pressed: None,
                    enabled: None,
                    tooltip: None,
                    large: false,
                })
            }

            /// Matn oldidagi belgi.
            pub fn icon(mut self, icon: IconData) -> Self {
                self.0.icon = Some(icon);
                self
            }

            /// Bosilganda. Ishlovchisiz tugma o'chirilgan holatda ko'rinadi.
            pub fn on_pressed(mut self, f: impl FnMut() + 'static) -> Self {
                self.0.on_pressed = Some(Box::new(f));
                self
            }

            /// Faol yoki yo'qligi (reaktiv bo'lishi mumkin).
            pub fn enabled(mut self, enabled: impl IntoBool) -> Self {
                self.0.enabled = Some(enabled.into_bool());
                self
            }

            pub fn tooltip(mut self, text: &str) -> Self {
                self.0.tooltip = Some(text.to_owned());
                self
            }

            /// Kattaroq tugma — `TextField` bilan bir qatorda turishi uchun.
            pub fn large(mut self) -> Self {
                self.0.large = true;
                self
            }
        }

        impl Widget for $name {
            fn into_view(self) -> View {
                self.0.build()
            }
        }
    };
}

text_button!(
    /// Asosiy harakat: to'liq rangli tugma.
    FilledButton,
    "nur-btn--filled"
);
text_button!(
    /// Ikkinchi darajali harakat: yumshoq rangli tugma.
    TonalButton,
    "nur-btn--tonal"
);
text_button!(
    /// Chegarali tugma.
    OutlinedButton,
    "nur-btn--outlined"
);
text_button!(
    /// Fonsiz, eng yengil tugma.
    TextButton,
    "nur-btn--text"
);

/// Faqat belgidan iborat dumaloq tugma. `tooltip` — ekran o'quvchilar uchun ham nom.
pub struct IconButton {
    icon: Prop,
    tooltip: Option<String>,
    danger: bool,
    on_pressed: Option<Handler>,
    enabled: Option<BoolProp>,
}

impl IconButton {
    pub fn new(icon: impl IntoIcon) -> Self {
        Self {
            icon: icon.into_icon(),
            tooltip: None,
            danger: false,
            on_pressed: None,
            enabled: None,
        }
    }

    pub fn tooltip(mut self, text: &str) -> Self {
        self.tooltip = Some(text.to_owned());
        self
    }

    /// Xavfli harakat (o'chirish) — ustiga kelganda qizil.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub fn on_pressed(mut self, f: impl FnMut() + 'static) -> Self {
        self.on_pressed = Some(Box::new(f));
        self
    }

    pub fn enabled(mut self, enabled: impl IntoBool) -> Self {
        self.enabled = Some(enabled.into_bool());
        self
    }
}

impl Widget for IconButton {
    fn into_view(self) -> View {
        let mut root = el("button").attr("type", "button").class("nur-icon-btn");
        if self.danger {
            root = root.class("nur-icon-btn--danger");
        }
        let root = root.child(
            el("span")
                .class("nur-icon")
                .attr("aria-hidden", "true")
                .style("--nur-i", self.icon),
        );
        apply_common(root, self.on_pressed, self.enabled, self.tooltip).into_view()
    }
}

/// Ekran burchagida suzib turuvchi asosiy harakat tugmasi.
pub struct FloatingActionButton {
    icon: IconData,
    label: Option<Prop>,
    tooltip: Option<String>,
    on_pressed: Option<Handler>,
}

impl FloatingActionButton {
    pub fn new(icon: IconData) -> Self {
        Self {
            icon,
            label: None,
            tooltip: None,
            on_pressed: None,
        }
    }

    /// Kengaytirilgan FAB: belgi + matn.
    pub fn label(mut self, label: impl IntoProp) -> Self {
        self.label = Some(label.into_prop());
        self
    }

    pub fn tooltip(mut self, text: &str) -> Self {
        self.tooltip = Some(text.to_owned());
        self
    }

    pub fn on_pressed(mut self, f: impl FnMut() + 'static) -> Self {
        self.on_pressed = Some(Box::new(f));
        self
    }
}

impl Widget for FloatingActionButton {
    fn into_view(self) -> View {
        let mut root = el("button")
            .attr("type", "button")
            .class("nur-fab")
            .child(Icon::new(self.icon));
        if let Some(label) = self.label {
            root = root.child(el("span").child(text(label)));
        }
        apply_common(root, self.on_pressed, None, self.tooltip).into_view()
    }
}
