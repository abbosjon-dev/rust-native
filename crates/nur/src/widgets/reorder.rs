//! Tartibini o'zgartirsa bo'ladigan ro'yxat (Flutter'dagi `ReorderableListView`).
//!
//! ```ignore
//! ReorderableListView::builder(
//!     move || steps.get(),
//!     |step| step.id,
//!     |step| StepTile { step },
//! )
//! .on_reorder(move |from, to| steps.update(|s| { let x = s.remove(from); s.insert(to, x); }))
//! ```
//!
//! - Sichqoncha va barmoq: qator chetidagi dastakni bosib sudrash. Qatorlar
//!   ko'rsatkich ortidan darhol joy almashadi (kalitli ro'yxat — tugunlar
//!   qayta qurilmaydi, faqat ko'chiriladi).
//! - Klaviatura: dastakda `↑`/`↓` — bitta yuqoriga/pastga, `Home`/`End` — boshiga/oxiriga.
//!
//! Ro'yxat holati ilovada qoladi: widget faqat `on_reorder(from, to)` ni chaqiradi.

use std::rc::Rc;

use super::icon::{Icon, Icons};
use crate::backend;
use crate::flow::each;
use crate::reactive::{Signal, signal};
use crate::view::{BoolProp, IntoBool, View, Widget, el};

type ReorderFn = Rc<dyn Fn(usize, usize)>;
type Enabled = Rc<dyn Fn() -> bool>;

pub struct ReorderableListView {
    view: Box<dyn FnOnce(Option<ReorderFn>, String, Enabled) -> View>,
    on_reorder: Option<ReorderFn>,
    handle_label: String,
    enabled: Enabled,
}

impl ReorderableListView {
    /// `key` — barqaror noyob kalit (`u64`): sudrash shu orqali qatorni taniydi.
    pub fn builder<T, W>(
        items: impl Fn() -> Vec<T> + 'static,
        key: impl Fn(&T) -> u64 + 'static,
        item_builder: impl Fn(T) -> W + 'static,
    ) -> Self
    where
        T: Clone + PartialEq + 'static,
        W: Widget + 'static,
    {
        let items = Rc::new(items);
        let key = Rc::new(key);
        Self {
            view: Box::new(move |on_reorder, label, enabled| {
                build(
                    Rc::new({
                        let (items, key) = (items.clone(), key.clone());
                        move || items().iter().map(|t| key(t)).collect()
                    }),
                    Box::new({
                        let key = key.clone();
                        move || {
                            items()
                                .into_iter()
                                .map(|t| (key(&t), t))
                                .collect::<Vec<_>>()
                        }
                    }),
                    Rc::new(move |t: T| item_builder(t).into_view()),
                    on_reorder,
                    label,
                    enabled,
                )
            }),
            on_reorder: None,
            handle_label: "Tartibni o'zgartirish".to_owned(),
            enabled: Rc::new(|| true),
        }
    }

    /// Element `from` o'rindan `to` o'ringa ko'chirilishi kerak (ikkalasi ham
    /// ko'chirishdan oldingi ro'yxatdagi indekslar).
    pub fn on_reorder(mut self, f: impl Fn(usize, usize) + 'static) -> Self {
        self.on_reorder = Some(Rc::new(f));
        self
    }

    /// Sudrash qachon mumkin (reaktiv). O'chiq paytda dastaklar yashiriladi —
    /// masalan, ro'yxat saralangan yoki filtrlangan bo'lsa.
    pub fn enabled(mut self, enabled: impl IntoBool) -> Self {
        self.enabled = match enabled.into_bool() {
            BoolProp::Static(v) => Rc::new(move || v),
            BoolProp::Dynamic(f) => Rc::from(f),
        };
        self
    }

    /// Dastakning ekran o'quvchilar uchun nomi.
    pub fn handle_label(mut self, label: &str) -> Self {
        self.handle_label = label.to_owned();
        self
    }
}

impl Widget for ReorderableListView {
    fn into_view(self) -> View {
        (self.view)(self.on_reorder, self.handle_label, self.enabled)
    }
}

/// Generic bo'lmagan qism: sudrash holati va ishlovchilar bitta nusxada.
fn build<T: Clone + PartialEq + 'static>(
    keys: Rc<dyn Fn() -> Vec<u64>>,
    items: Box<dyn Fn() -> Vec<(u64, T)>>,
    render: Rc<dyn Fn(T) -> View>,
    on_reorder: Option<ReorderFn>,
    label: String,
    enabled: Enabled,
) -> View {
    let enabled: Enabled = if on_reorder.is_some() {
        enabled
    } else {
        Rc::new(|| false)
    };
    let dragging: Signal<Option<u64>> = signal(None);
    let index_of = {
        let keys = keys.clone();
        move |k: u64| keys().iter().position(|x| *x == k)
    };
    let index_of = Rc::new(index_of);
    let move_item = {
        let (on_reorder, index_of) = (on_reorder.clone(), index_of.clone());
        Rc::new(move |key: u64, to: usize| {
            let (Some(f), Some(from)) = (on_reorder.as_ref(), index_of(key)) else {
                return;
            };
            if from != to {
                f(from, to);
            }
        })
    };

    let parse = |v: &str| v.parse::<u64>().ok();
    let root = el("div")
        .class("nur-list nur-reorder")
        .attr("role", "list")
        .class_if("is-reordering", move || dragging.with(Option::is_some))
        .on("pointerdown", {
            let enabled = enabled.clone();
            move |e| {
                if e.key == "handle" && enabled() {
                    dragging.set(parse(&e.value));
                }
            }
        })
        .on("pointermove", {
            let (move_item, index_of) = (move_item.clone(), index_of.clone());
            move |e| {
                let (Some(key), Some(over)) = (dragging.get_untracked(), parse(&e.value)) else {
                    return;
                };
                if let Some(to) = index_of(over) {
                    move_item(key, to);
                }
            }
        })
        .on("pointerup", move |_| dragging.set(None))
        .on("pointercancel", move |_| dragging.set(None));

    let label: Rc<str> = label.into();
    root.child(each(
        items,
        |(k, _): &(u64, T)| *k,
        move |(k, item): (u64, T)| {
            let mut handle = el("button")
                .attr("type", "button")
                .class("nur-reorder__handle")
                .attr("data-drag-handle", "")
                .aria_label(&*label)
                .disabled({
                    let enabled = enabled.clone();
                    move || !enabled()
                })
                .child(Icon::new(Icons::DRAG).size(20));
            let handle_node = handle.node();
            let (move_item, keys) = (move_item.clone(), keys.clone());
            let enabled = enabled.clone();
            handle = handle.on_key(move |key| {
                if !enabled() {
                    return;
                }
                let list = keys();
                let Some(at) = list.iter().position(|x| *x == k) else {
                    return;
                };
                let to = match key {
                    "ArrowUp" => at.checked_sub(1),
                    "ArrowDown" => (at + 1 < list.len()).then_some(at + 1),
                    "Home" => Some(0),
                    "End" => Some(list.len() - 1),
                    _ => None,
                };
                if let Some(to) = to {
                    move_item(k, to);
                    // Ko'chirilgan tugun fokusni yo'qotadi — qaytaramiz.
                    backend::current().focus(handle_node);
                }
            });
            el("div")
                .class("nur-reorder__item")
                .attr("role", "listitem")
                .attr("data-key", k.to_string())
                .class_if("is-dragging", move || dragging.get() == Some(k))
                .child(handle)
                .child(el("div").class("nur-reorder__body").child(render(item)))
        },
    ))
    .into_view()
}
