//! Tanlash widgetlari: [`DropdownButton`] va [`Slider`].
//!
//! Ikkalasi ham platformaning o'z boshqaruv elementiga (`<select>`,
//! `<input type=range>`) quriladi: telefonda tizim ro'yxati ochiladi,
//! klaviatura va ekran o'quvchilar bepul ishlaydi.

use std::rc::Rc;

use super::icon::{Icon, Icons};
use crate::reactive::Signal;
use crate::view::{IntoProp, Prop, View, Widget, el, text};

/// Ochiladigan ro'yxatdan bitta qiymat tanlash.
///
/// ```ignore
/// DropdownButton::new(priority)
///     .label("Muhimlik")
///     .item(Priority::Low, "Past")
///     .item(Priority::High, "Yuqori")
///     .on_changed(|p| save(p))
/// ```
pub struct DropdownButton<T: Copy + PartialEq + 'static> {
    selected: Signal<T>,
    items: Vec<(T, String)>,
    label: Option<Prop>,
    on_changed: Option<Box<dyn FnMut(T)>>,
}

impl<T: Copy + PartialEq + 'static> DropdownButton<T> {
    pub fn new(selected: Signal<T>) -> Self {
        Self {
            selected,
            items: Vec::new(),
            label: None,
            on_changed: None,
        }
    }

    pub fn item(mut self, value: T, label: &str) -> Self {
        self.items.push((value, label.to_owned()));
        self
    }

    /// Bir nechta variant birdaniga: `.items(Priority::OPTIONS)`.
    pub fn items<'a>(mut self, items: impl IntoIterator<Item = (T, &'a str)>) -> Self {
        for (value, label) in items {
            self.items.push((value, label.to_owned()));
        }
        self
    }

    /// Maydon ustidagi nom.
    pub fn label(mut self, label: impl IntoProp) -> Self {
        self.label = Some(label.into_prop());
        self
    }

    /// Foydalanuvchi yangi qiymat tanlaganda (signal allaqachon yangilangan).
    pub fn on_changed(mut self, f: impl FnMut(T) + 'static) -> Self {
        self.on_changed = Some(Box::new(f));
        self
    }
}

impl<T: Copy + PartialEq + 'static> Widget for DropdownButton<T> {
    fn into_view(self) -> View {
        let selected = self.selected;
        let values: Rc<Vec<T>> = Rc::new(self.items.iter().map(|(v, _)| *v).collect());
        let mut on_changed = self.on_changed;

        let mut select = el("select").class("nur-dropdown__select").on("change", {
            let values = values.clone();
            move |e| {
                let picked = e.value.parse::<usize>().ok().and_then(|i| values.get(i));
                if let Some(&value) = picked {
                    selected.set_if_changed(value);
                    if let Some(f) = on_changed.as_mut() {
                        f(value);
                    }
                }
            }
        });
        for (index, (value, label)) in self.items.into_iter().enumerate() {
            select = select.child(
                el("option")
                    .attr("value", index.to_string())
                    .bool_prop("selected", move || selected.with(|s| *s == value))
                    .child(label),
            );
        }

        let mut root = el("label").class("nur-field nur-dropdown");
        if let Some(label) = self.label {
            root = root.child(el("span").class("nur-field__label").child(text(label)));
        }
        root.child(
            el("div")
                .class("nur-field__box")
                .child(select)
                .child(Icon::new(Icons::EXPAND_MORE).size(20)),
        )
        .into_view()
    }
}

/// Oraliqdan butun son tanlash (Flutter'dagi `Slider`, `divisions` bilan).
///
/// ```ignore
/// Slider::new(minutes)
///     .range(5, 120)
///     .step(5)
///     .label("Davomiyligi")
///     .value_text(|m| format!("{m} daqiqa"))
/// ```
///
/// Qiymat butun son: `f32`ni matnga aylantirish wasm'ga ~17 KB qo'shadi,
/// interfeysda esa deyarli har doim butun qadam kerak.
pub struct Slider {
    value: Signal<i32>,
    min: i32,
    max: i32,
    step: i32,
    label: Option<Prop>,
    value_text: Option<Rc<dyn Fn(i32) -> String>>,
    on_changed: Option<Box<dyn FnMut(i32)>>,
}

impl Slider {
    pub fn new(value: Signal<i32>) -> Self {
        Self {
            value,
            min: 0,
            max: 100,
            step: 1,
            label: None,
            value_text: None,
            on_changed: None,
        }
    }

    /// Chegaralar (ikkalasi ham kiradi). Standart: 0–100.
    pub fn range(mut self, min: i32, max: i32) -> Self {
        self.min = min.min(max);
        self.max = max.max(min);
        self
    }

    pub fn step(mut self, step: i32) -> Self {
        self.step = step.max(1);
        self
    }

    pub fn label(mut self, label: impl IntoProp) -> Self {
        self.label = Some(label.into_prop());
        self
    }

    /// Joriy qiymat yonida ko'rsatiladigan matn (ekran o'quvchilarga ham aytiladi).
    pub fn value_text(mut self, f: impl Fn(i32) -> String + 'static) -> Self {
        self.value_text = Some(Rc::new(f));
        self
    }

    pub fn on_changed(mut self, f: impl FnMut(i32) + 'static) -> Self {
        self.on_changed = Some(Box::new(f));
        self
    }
}

impl Widget for Slider {
    fn into_view(self) -> View {
        let Self {
            value,
            min,
            max,
            step,
            ..
        } = self;
        let mut on_changed = self.on_changed;
        // Butun sonli foiz: to'ldirilgan qism uchun.
        let fill = move || {
            let span = i64::from(max - min).max(1);
            let at = i64::from(value.get().clamp(min, max) - min);
            format!("{}%", at * 100 / span)
        };

        let mut input = el("input")
            .attr("type", "range")
            .class("nur-slider__input")
            .attr("min", min.to_string())
            .attr("max", max.to_string())
            .attr("step", step.to_string())
            .prop("value", move || value.get().to_string())
            .style("--nur-fill", fill)
            .on_input(move |raw| {
                let Ok(v) = raw.trim().parse::<i32>() else {
                    return;
                };
                let v = v.clamp(min, max);
                if value.get() != v {
                    value.set(v);
                    if let Some(f) = on_changed.as_mut() {
                        f(v);
                    }
                }
            });
        if let Some(f) = self.value_text.clone() {
            input = input.attr("aria-valuetext", move || f(value.get()));
        }

        let mut root = el("label").class("nur-slider");
        if self.label.is_some() || self.value_text.is_some() {
            let mut head = el("span").class("nur-slider__head");
            if let Some(label) = self.label {
                head = head.child(el("span").class("nur-field__label").child(text(label)));
            }
            if let Some(f) = self.value_text {
                head = head.child(
                    el("span")
                        .class("nur-slider__value")
                        .child(text(move || f(value.get()))),
                );
            }
            root = root.child(head);
        }
        root.child(input).into_view()
    }
}
