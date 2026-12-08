//! Kiritish widgetlari.

use super::icon::{Icon, IconData};
use crate::flow::when;
use std::rc::Rc;

use crate::backend;
use crate::reactive::{Signal, effect, signal};
use crate::view::{BoolProp, IntoBool, IntoProp, Prop, View, Widget, el, text};

type StrHandler = Box<dyn FnMut(String)>;
type Handler = Box<dyn FnMut()>;

/// Matn maydoni. Qiymat `Signal<String>` ga ikki tomonlama bog'lanadi
/// (Flutter'dagi `TextEditingController` o'rnida).
///
/// ```ignore
/// TextField::new(name)
///     .label("Ism")
///     .hint("Ismingizni yozing")
///     .error(move || error.get())
///     .on_submitted(|value| save(value))
/// ```
pub struct TextField {
    value: Signal<String>,
    kind: &'static str,
    label: Option<Prop>,
    hint: Option<Prop>,
    error: Option<Box<dyn Fn() -> Option<String>>>,
    prefix: Option<IconData>,
    clearable: bool,
    max_length: Option<usize>,
    autofocus: bool,
    dense: bool,
    lines: u32,
    on_changed: Option<StrHandler>,
    on_submitted: Option<StrHandler>,
    on_escape: Option<Handler>,
    on_blur: Option<Handler>,
}

impl TextField {
    pub fn new(value: Signal<String>) -> Self {
        Self {
            value,
            kind: "text",
            label: None,
            hint: None,
            error: None,
            prefix: None,
            clearable: false,
            max_length: None,
            autofocus: false,
            dense: false,
            lines: 1,
            on_changed: None,
            on_submitted: None,
            on_escape: None,
            on_blur: None,
        }
    }

    /// Sana maydoni: qiymat `"YYYY-MM-DD"` yoki bo'sh satr. Brauzer/OS o'zining
    /// sana tanlagichini ko'rsatadi (telefonda — tizim g'ildiragi).
    pub fn date(value: Signal<String>) -> Self {
        Self {
            kind: "date",
            ..Self::new(value)
        }
    }

    /// Maydon ustidagi nom.
    pub fn label(mut self, label: impl IntoProp) -> Self {
        self.label = Some(label.into_prop());
        self
    }

    /// Bo'sh maydondagi yordamchi matn.
    pub fn hint(mut self, hint: impl IntoProp) -> Self {
        self.hint = Some(hint.into_prop());
        self
    }

    /// Xato matni (reaktiv). `None` — xato yo'q.
    pub fn error(mut self, error: impl Fn() -> Option<String> + 'static) -> Self {
        self.error = Some(Box::new(error));
        self
    }

    /// Maydon ichidagi chap belgi.
    pub fn prefix_icon(mut self, icon: IconData) -> Self {
        self.prefix = Some(icon);
        self
    }

    /// Matn bor paytda o'ngda "Tozalash" (×) tugmasi chiqadi.
    pub fn clearable(mut self) -> Self {
        self.clearable = true;
        self
    }

    /// Qidiruv maydoni: lupa belgisi, tozalash tugmasi va `type="search"`.
    pub fn search(value: Signal<String>) -> Self {
        Self {
            kind: "search",
            ..Self::new(value)
        }
        .prefix_icon(super::icon::Icons::SEARCH)
        .clearable()
    }

    pub fn max_length(mut self, n: usize) -> Self {
        self.max_length = Some(n);
        self
    }

    /// Ekranga chiqqanda fokus oladi.
    pub fn autofocus(mut self) -> Self {
        self.autofocus = true;
        self
    }

    /// Ko'p qatorli maydon (`<textarea>`), ko'rinadigan qatorlar soni. Enter yangi
    /// qator boshlaydi, shuning uchun `on_submitted` chaqirilmaydi.
    pub fn lines(mut self, rows: u32) -> Self {
        self.lines = rows.max(1);
        self
    }

    /// Ixcham ko'rinish (ro'yxat ichida tahrirlash uchun).
    pub fn dense(mut self) -> Self {
        self.dense = true;
        self
    }

    pub fn on_changed(mut self, f: impl FnMut(String) + 'static) -> Self {
        self.on_changed = Some(Box::new(f));
        self
    }

    /// Enter bosilganda — joriy qiymat bilan.
    pub fn on_submitted(mut self, f: impl FnMut(String) + 'static) -> Self {
        self.on_submitted = Some(Box::new(f));
        self
    }

    pub fn on_escape(mut self, f: impl FnMut() + 'static) -> Self {
        self.on_escape = Some(Box::new(f));
        self
    }

    /// Fokus yo'qolganda.
    pub fn on_blur(mut self, f: impl FnMut() + 'static) -> Self {
        self.on_blur = Some(Box::new(f));
        self
    }
}

impl Widget for TextField {
    fn into_view(self) -> View {
        let value = self.value;

        let multiline = self.lines > 1;
        let mut input = if multiline {
            el("textarea")
                .class("nur-field__input")
                .class("nur-field__input--multi")
                .attr("rows", self.lines.to_string())
        } else {
            el("input")
                .class("nur-field__input")
                .attr("type", self.kind)
        }
        .attr("autocomplete", "off")
        .prop("value", move || value.get())
        .on_input(move |v| value.set(v));
        if let Some(hint) = self.hint {
            input = input.attr("placeholder", hint);
        }
        if let Some(n) = self.max_length {
            input = input.attr("maxlength", n.to_string());
        }
        if let Some(f) = self.on_changed {
            input = input.on_input(f);
        }
        if self.on_submitted.is_some() || self.on_escape.is_some() {
            let (mut submit, mut escape) = (self.on_submitted, self.on_escape);
            input = input.on("keydown", move |e| match e.key.as_str() {
                "Enter" if !multiline => {
                    if let Some(f) = submit.as_mut() {
                        f(e.value.clone())
                    }
                }
                "Escape" => {
                    if let Some(f) = escape.as_mut() {
                        f()
                    }
                }
                _ => {}
            });
        }
        if let Some(f) = self.on_blur {
            input = input.on_blur(f);
        }
        if self.autofocus {
            input = input.focused();
        }

        let mut root = el("label").class("nur-field");
        if self.dense {
            root = root.class("nur-field--dense");
        }
        if let Some(label) = self.label {
            root = root.child(el("span").class("nur-field__label").child(text(label)));
        }

        let mut field_box = el("div").class("nur-field__box");
        if let Some(icon) = self.prefix {
            field_box = field_box.child(Icon::new(icon));
        }
        let input_node = input.node();
        field_box = field_box.child(input);
        if self.clearable {
            field_box = field_box.child(when(
                move || value.with(|v| !v.is_empty()),
                move || {
                    super::button::IconButton::new(super::icon::Icons::CLOSE)
                        .tooltip("Tozalash")
                        .on_pressed(move || {
                            value.set(String::new());
                            crate::backend::current().focus(input_node);
                        })
                },
            ));
        }
        root = root.child(field_box);

        if let Some(error) = self.error {
            let error = std::rc::Rc::new(error);
            let has = error.clone();
            let msg = error.clone();
            root = root
                .class_if("has-error", move || has().is_some())
                .child(when(
                    move || error().is_some(),
                    move || {
                        let msg = msg.clone();
                        el("span")
                            .class("nur-field__error")
                            .attr("role", "alert")
                            .child(text(move || msg().unwrap_or_default()))
                    },
                ));
        }
        root.into_view()
    }
}

/// Checkbox va Switch uchun umumiy asos.
struct Toggle {
    class: &'static str,
    role: Option<&'static str>,
    value: BoolProp,
    label: Option<String>,
    on_changed: Option<Box<dyn FnMut(bool)>>,
}

impl Toggle {
    /// "Boshqariladigan" element (Flutter'dagidek): ko'rinish doim `value`ni
    /// aks ettiradi. Foydalanuvchi bosganda brauzer belgini o'zi almashtiradi —
    /// agar ilova qiymatni o'zgartirmasa (masalan, takrorlanadigan vazifa
    /// "bajarilmagan" bo'lib qoladi), belgi darhol qaytariladi.
    fn build(self) -> View {
        let value: Rc<dyn Fn() -> bool> = match self.value {
            BoolProp::Static(v) => Rc::new(move || v),
            BoolProp::Dynamic(f) => Rc::from(f),
        };
        let resync = signal(0u32);
        let mut root = el("input").attr("type", "checkbox").class(self.class);
        let node = root.node();
        effect(move || {
            resync.get();
            let checked = value();
            backend::current().set_bool_property(node, "checked", checked);
        });
        if let Some(role) = self.role {
            root = root.attr("role", role);
        }
        if let Some(label) = self.label {
            root = root.aria_label(label);
        }
        match self.on_changed {
            Some(mut f) => {
                root = root.on_toggle(move |checked| {
                    f(checked);
                    resync.update(|n| *n = n.wrapping_add(1));
                })
            }
            None => root = root.disabled(true),
        }
        root.into_view()
    }
}

macro_rules! toggle_widget {
    ($(#[$doc:meta])* $name:ident, $class:literal, $role:expr) => {
        $(#[$doc])*
        pub struct $name(Toggle);

        impl $name {
            pub fn new(value: impl IntoBool) -> Self {
                Self(Toggle {
                    class: $class,
                    role: $role,
                    value: value.into_bool(),
                    label: None,
                    on_changed: None,
                })
            }

            /// Holat o'zgarganda — yangi qiymat bilan.
            pub fn on_changed(mut self, f: impl FnMut(bool) + 'static) -> Self {
                self.0.on_changed = Some(Box::new(f));
                self
            }

            /// Ekran o'quvchilar uchun nom.
            pub fn semantic_label(mut self, label: &str) -> Self {
                self.0.label = Some(label.to_owned());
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

toggle_widget!(
    /// Belgilash katakchasi.
    Checkbox,
    "nur-checkbox",
    None
);
toggle_widget!(
    /// Yoqish/o'chirish kalitchasi.
    Switch,
    "nur-switch",
    Some("switch")
);

/// Bir nechta variantdan bittasini tanlash.
///
/// ```ignore
/// SegmentedButton::new(filter)
///     .segment(Filter::All, "Hammasi")
///     .segment(Filter::Done, "Bajarilgan")
/// ```
pub struct SegmentedButton<T> {
    selected: Signal<T>,
    segments: Vec<(T, String)>,
}

impl<T: Copy + PartialEq + 'static> SegmentedButton<T> {
    pub fn new(selected: Signal<T>) -> Self {
        Self {
            selected,
            segments: Vec::new(),
        }
    }

    pub fn segment(mut self, value: T, label: &str) -> Self {
        self.segments.push((value, label.to_owned()));
        self
    }
}

impl<T: Copy + PartialEq + 'static> Widget for SegmentedButton<T> {
    fn into_view(self) -> View {
        let selected = self.selected;
        let mut root = el("div").class("nur-seg").attr("role", "tablist");
        for (value, label) in self.segments {
            root = root.child(
                el("button")
                    .attr("type", "button")
                    .attr("role", "tab")
                    .class("nur-seg__item")
                    .class_if("is-active", move || selected.get() == value)
                    .attr("aria-selected", move || selected.get() == value)
                    .on_click(move || selected.set(value))
                    .child(label),
            );
        }
        root.into_view()
    }
}
