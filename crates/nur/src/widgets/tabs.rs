//! Yorliqlar (tabs) — Flutter'dagi `TabBar` va `TabBarView`.
//!
//! ```ignore
//! // Faqat yorliqlar paneli (qiymat — istalgan `Copy` tur):
//! TabBar::new(filter)
//!     .tab(Filter::All, "Hammasi")
//!     .tab(Filter::Active, "Faol")
//!
//! // Yorliqlar + tarkib:
//! Tabs::new()
//!     .tab("Umumiy", Overview)
//!     .tab_icon(Icons::CHECK, "Bajarilgan", DoneList)
//! ```
//!
//! Klaviatura: `←`/`→` — qo'shni yorliq, `Home`/`End` — birinchi/oxirgi
//! (WAI-ARIA tablist namunasi, "roving tabindex").

use std::rc::Rc;

use super::icon::{Icon, IconData};
use super::{Child, lazy};
use crate::backend::{self, NodeId};
use crate::reactive::{Signal, signal};
use crate::view::{IntoProp, Prop, View, Widget, el, text};

struct TabItem<T> {
    value: T,
    label: Prop,
    icon: Option<IconData>,
    badge: Option<Prop>,
}

/// Yorliqlar paneli. Tanlangan qiymat `Signal<T>` da.
pub struct TabBar<T: Copy + PartialEq + 'static> {
    selected: Signal<T>,
    tabs: Vec<TabItem<T>>,
}

impl<T: Copy + PartialEq + 'static> TabBar<T> {
    pub fn new(selected: Signal<T>) -> Self {
        Self {
            selected,
            tabs: Vec::new(),
        }
    }

    /// Yorliq qo'shadi. Nom reaktiv bo'lishi mumkin: `move || format!("Faol · {n}")`.
    pub fn tab(mut self, value: T, label: impl IntoProp) -> Self {
        self.tabs.push(TabItem {
            value,
            label: label.into_prop(),
            icon: None,
            badge: None,
        });
        self
    }

    /// Oxirgi qo'shilgan yorliqqa son/belgi (reaktiv bo'lishi mumkin).
    pub fn badge(mut self, badge: impl IntoProp) -> Self {
        if let Some(tab) = self.tabs.last_mut() {
            tab.badge = Some(badge.into_prop());
        }
        self
    }

    /// Belgili yorliq.
    pub fn tab_icon(mut self, value: T, icon: IconData, label: impl IntoProp) -> Self {
        self.tabs.push(TabItem {
            value,
            label: label.into_prop(),
            icon: Some(icon),
            badge: None,
        });
        self
    }
}

impl<T: Copy + PartialEq + 'static> Widget for TabBar<T> {
    fn into_view(self) -> View {
        let selected = self.selected;
        let values: Rc<Vec<T>> = Rc::new(self.tabs.iter().map(|t| t.value).collect());
        let nodes: Rc<std::cell::RefCell<Vec<NodeId>>> = Rc::default();

        let mut root = el("div").class("nur-tabs").attr("role", "tablist");
        for (index, tab) in self.tabs.into_iter().enumerate() {
            let value = tab.value;
            let active = move || selected.with(|s| *s == value);
            let (values, nodes_for_key) = (values.clone(), nodes.clone());
            let mut button = el("button")
                .attr("type", "button")
                .class("nur-tab")
                .class_if("is-active", active)
                .attr("role", "tab")
                .attr("aria-selected", move || active().to_string())
                .attr("tabindex", move || if active() { "0" } else { "-1" })
                .on_click(move || selected.set_if_changed(value))
                .on_key(move |key| {
                    let last = values.len().saturating_sub(1);
                    let target = match key {
                        "ArrowRight" => Some(if index >= last { 0 } else { index + 1 }),
                        "ArrowLeft" => Some(if index == 0 { last } else { index - 1 }),
                        "Home" => Some(0),
                        "End" => Some(last),
                        _ => None,
                    };
                    if let Some(i) = target {
                        selected.set_if_changed(values[i]);
                        if let Some(node) = nodes_for_key.borrow().get(i) {
                            backend::current().focus(*node);
                        }
                    }
                });
            if let Some(icon) = tab.icon {
                button = button.child(Icon::new(icon).size(18));
            }
            button = button.child(el("span").child(text(tab.label)));
            if let Some(badge) = tab.badge {
                button = button.child(el("span").class("nur-tab__badge").child(text(badge)));
            }
            nodes.borrow_mut().push(button.node());
            root = root.child(button);
        }
        root.into_view()
    }
}

/// Yorliqlar va ularning tarkibi. Yashirilgan yorliqlar holatini saqlaydi.
#[derive(Default)]
pub struct Tabs {
    selected: Option<Signal<usize>>,
    tabs: Vec<(Prop, Option<IconData>, Child)>,
}

impl Tabs {
    pub fn new() -> Self {
        Self::default()
    }

    /// Tanlangan yorliq indeksini tashqaridan boshqarish (standart: ichki holat, 0).
    pub fn selected(mut self, index: Signal<usize>) -> Self {
        self.selected = Some(index);
        self
    }

    pub fn tab(mut self, label: impl IntoProp, content: impl Widget + 'static) -> Self {
        self.tabs.push((label.into_prop(), None, lazy(content)));
        self
    }

    pub fn tab_icon(
        mut self,
        icon: IconData,
        label: impl IntoProp,
        content: impl Widget + 'static,
    ) -> Self {
        self.tabs
            .push((label.into_prop(), Some(icon), lazy(content)));
        self
    }
}

impl Widget for Tabs {
    fn into_view(self) -> View {
        let selected = self.selected.unwrap_or_else(|| signal(0));
        let mut bar = TabBar::new(selected);
        let mut panels = Vec::new();
        for (index, (label, icon, content)) in self.tabs.into_iter().enumerate() {
            bar.tabs.push(TabItem {
                value: index,
                label,
                icon,
                badge: None,
            });
            panels.push(content);
        }
        let mut root = el("div").class("nur-tabs-view").child(bar);
        for (index, content) in panels.into_iter().enumerate() {
            root = root.child(
                el("div")
                    .class("nur-tab-panel")
                    .attr("role", "tabpanel")
                    .bool_prop("hidden", move || selected.get() != index)
                    .child(content()),
            );
        }
        root.into_view()
    }
}
