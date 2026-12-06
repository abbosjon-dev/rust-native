//! Reaktiv tuzilma: shartli ko'rinish va ro'yxat.

use std::hash::Hash;

use crate::flow::{each, show};
use crate::view::{View, Widget};

type Build = Box<dyn Fn() -> View>;

/// Shartga qarab widget ko'rsatadi. Shart o'zgargandagina qayta quriladi.
///
/// ```ignore
/// Show::when(move || tasks.with(Vec::is_empty), || Text::new("Bo'sh"))
///     .otherwise(move || TaskList { tasks })
/// ```
pub struct Show {
    cond: Box<dyn Fn() -> bool>,
    then: Build,
    otherwise: Build,
}

impl Show {
    pub fn when<W: Widget>(
        cond: impl Fn() -> bool + 'static,
        then: impl Fn() -> W + 'static,
    ) -> Self {
        Self {
            cond: Box::new(cond),
            then: Box::new(move || then().into_view()),
            otherwise: Box::new(|| ().into_view()),
        }
    }

    pub fn otherwise<W: Widget>(mut self, f: impl Fn() -> W + 'static) -> Self {
        self.otherwise = Box::new(move || f().into_view());
        self
    }
}

impl Widget for Show {
    fn into_view(self) -> View {
        let Show {
            cond,
            then,
            otherwise,
        } = self;
        show(cond, then, otherwise)
    }
}

/// Kalitli ro'yxat (Flutter'dagi `ListView.builder`). Faqat o'zgargan
/// elementlar qayta quriladi, qolganlari joyida qoladi.
///
/// ```ignore
/// ListView::builder(move || tasks.get(), |t| t.id, |t| TaskTile { task: t })
/// ```
pub struct ListView {
    view: Box<dyn FnOnce() -> View>,
}

impl ListView {
    pub fn builder<T, K, W>(
        items: impl Fn() -> Vec<T> + 'static,
        key: impl Fn(&T) -> K + 'static,
        item_builder: impl Fn(T) -> W + 'static,
    ) -> Self
    where
        T: Clone + PartialEq + 'static,
        K: Eq + Hash + Clone + 'static,
        W: Widget,
    {
        Self {
            view: Box::new(move || {
                let list = crate::view::el("div")
                    .class("nur-list")
                    .attr("role", "list");
                list.child(each(items, key, item_builder)).into_view()
            }),
        }
    }
}

impl Widget for ListView {
    fn into_view(self) -> View {
        (self.view)()
    }
}
