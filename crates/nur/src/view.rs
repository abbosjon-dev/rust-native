//! # Widget poydevori
//!
//! Hamma narsa — [`Widget`]. Tayyor widgetlar (`Column`, `Text`, `FilledButton`...)
//! [`crate::widgets`] da. O'z widgetingizni Flutter'dagidek yozasiz:
//!
//! ```ignore
//! struct Greeting { name: String }
//!
//! impl StatelessWidget for Greeting {
//!     fn build(self) -> impl Widget {
//!         Text::new(format!("Salom, {}!", self.name)).headline()
//!     }
//! }
//! ```
//!
//! Qiymat oddiy (`"matn"`) bo'lsa bir marta yoziladi; closure (`move || ...`)
//! bo'lsa — reaktiv bo'ladi va faqat o'sha joy yangilanadi.
//!
//! [`El`] — past darajali "qochish yo'li": istalgan HTML elementni qo'lda qurish.

use crate::backend::{self, NodeId};
use crate::events::{self, Event};
use crate::reactive::{effect, on_cleanup};

/// Tayyor (platformada yaratilgan) tugun.
pub struct View {
    node: NodeId,
}

impl View {
    pub(crate) fn from_node(node: NodeId) -> Self {
        Self { node }
    }

    pub fn node(&self) -> NodeId {
        self.node
    }
}

/// Ekranga chiziladigan har qanday narsa.
pub trait Widget {
    /// Widgetni platforma tuguniga aylantiradi. Odatda o'zingiz chaqirmaysiz.
    fn into_view(self) -> View;
}

/// Holatsiz (stateless) widget — boshqa widgetlardan yig'iladi.
/// Ichki holat kerak bo'lsa, `build` ichida `signal(...)` yarating.
pub trait StatelessWidget {
    fn build(self) -> impl Widget;
}

impl<T: StatelessWidget> Widget for T {
    fn into_view(self) -> View {
        self.build().into_view()
    }
}

// ───────────────────────────── Xossalar ─────────────────────────────

/// Matnli xossa: statik yoki reaktiv.
pub enum Prop {
    Static(String),
    Dynamic(Box<dyn Fn() -> String>),
}

pub trait IntoProp {
    fn into_prop(self) -> Prop;
}

impl IntoProp for &str {
    fn into_prop(self) -> Prop {
        Prop::Static(self.to_owned())
    }
}

impl IntoProp for String {
    fn into_prop(self) -> Prop {
        Prop::Static(self)
    }
}

impl IntoProp for &String {
    fn into_prop(self) -> Prop {
        Prop::Static(self.clone())
    }
}

impl<F, S> IntoProp for F
where
    F: Fn() -> S + 'static,
    S: ToString,
{
    fn into_prop(self) -> Prop {
        Prop::Dynamic(Box::new(move || self().to_string()))
    }
}

/// Mantiqiy xossa: statik yoki reaktiv.
pub enum BoolProp {
    Static(bool),
    Dynamic(Box<dyn Fn() -> bool>),
}

pub trait IntoBool {
    fn into_bool(self) -> BoolProp;
}

/// Teskari qiymat: `!enabled`.
impl std::ops::Not for BoolProp {
    type Output = BoolProp;

    fn not(self) -> BoolProp {
        match self {
            BoolProp::Static(v) => BoolProp::Static(!v),
            BoolProp::Dynamic(f) => BoolProp::Dynamic(Box::new(move || !f())),
        }
    }
}

impl IntoBool for BoolProp {
    fn into_bool(self) -> BoolProp {
        self
    }
}

impl IntoProp for Prop {
    fn into_prop(self) -> Prop {
        self
    }
}

impl IntoBool for bool {
    fn into_bool(self) -> BoolProp {
        BoolProp::Static(self)
    }
}

impl<F: Fn() -> bool + 'static> IntoBool for F {
    fn into_bool(self) -> BoolProp {
        BoolProp::Dynamic(Box::new(self))
    }
}

/// Xossani qo'llaydi: statik bo'lsa bir marta, reaktiv bo'lsa har o'zgarishda
/// (bir xil qiymat qayta yozilmaydi).
pub(crate) fn bind(prop: Prop, apply: impl Fn(&str) + 'static) {
    match prop {
        Prop::Static(v) => apply(&v),
        Prop::Dynamic(f) => {
            let mut last: Option<String> = None;
            effect(move || {
                let v = f();
                if last.as_ref() != Some(&v) {
                    apply(&v);
                    last = Some(v);
                }
            });
        }
    }
}

pub(crate) fn bind_bool(prop: BoolProp, apply: impl Fn(bool) + 'static) {
    match prop {
        BoolProp::Static(v) => apply(v),
        BoolProp::Dynamic(f) => {
            let mut last: Option<bool> = None;
            effect(move || {
                let v = f();
                if last != Some(v) {
                    apply(v);
                    last = Some(v);
                }
            });
        }
    }
}

// ───────────────────────────── Tugunlar ─────────────────────────────

/// Element yaratadi va uni joriy owner'ga bog'laydi (owner o'chsa — bo'shatiladi).
pub(crate) fn create_node(tag: &str) -> NodeId {
    let node = backend::current().create_element(tag);
    on_cleanup(move || backend::current().release(node));
    node
}

fn create_text_node(text: &str) -> NodeId {
    let node = backend::current().create_text(text);
    on_cleanup(move || backend::current().release(node));
    node
}

/// Matn tuguni. `text("salom")` yoki `text(move || count.get())`.
pub fn text(value: impl IntoProp) -> View {
    match value.into_prop() {
        Prop::Static(s) => View::from_node(create_text_node(&s)),
        dynamic => {
            let node = create_text_node("");
            bind(dynamic, move |s| backend::current().set_text(node, s));
            View::from_node(node)
        }
    }
}

/// Ixtiyoriy HTML element.
pub fn el(tag: &str) -> El {
    El {
        node: create_node(tag),
        classes: Vec::new(),
        toggles: Vec::new(),
    }
}

/// Element builderi — Nur'dagi barcha komponentlarning asosi.
pub struct El {
    node: NodeId,
    classes: Vec<String>,
    toggles: Vec<(String, Box<dyn Fn() -> bool>)>,
}

impl El {
    pub fn node(&self) -> NodeId {
        self.node
    }

    /// Bir yoki bir nechta klass (bo'sh joy bilan ajratilgan).
    pub fn class(mut self, names: &str) -> Self {
        for name in names.split_whitespace() {
            if !self.classes.iter().any(|c| c == name) {
                self.classes.push(name.to_owned());
            }
        }
        self
    }

    /// Shart rost bo'lganda klass qo'shiladi (reaktiv).
    pub fn class_if(mut self, name: &str, cond: impl Fn() -> bool + 'static) -> Self {
        self.toggles.push((name.to_owned(), Box::new(cond)));
        self
    }

    pub fn attr(self, name: &str, value: impl IntoProp) -> Self {
        let (node, name) = (self.node, name.to_owned());
        bind(value.into_prop(), move |v| {
            backend::current().set_attribute(node, &name, v)
        });
        self
    }

    pub fn prop(self, name: &str, value: impl IntoProp) -> Self {
        let (node, name) = (self.node, name.to_owned());
        bind(value.into_prop(), move |v| {
            backend::current().set_property(node, &name, v)
        });
        self
    }

    pub fn bool_prop(self, name: &str, value: impl IntoBool) -> Self {
        let (node, name) = (self.node, name.to_owned());
        bind_bool(value.into_bool(), move |v| {
            backend::current().set_bool_property(node, &name, v)
        });
        self
    }

    /// Inline CSS xossasi: `.style("color", "red")`.
    pub fn style(self, name: &str, value: impl IntoProp) -> Self {
        let (node, name) = (self.node, name.to_owned());
        bind(value.into_prop(), move |v| {
            backend::current().set_style(node, &name, v)
        });
        self
    }

    pub fn id(self, value: impl IntoProp) -> Self {
        self.attr("id", value)
    }

    pub fn title(self, value: impl IntoProp) -> Self {
        self.attr("title", value)
    }

    pub fn placeholder(self, value: impl IntoProp) -> Self {
        self.attr("placeholder", value)
    }

    /// Ekran o'quvchilar (accessibility) uchun nom.
    pub fn aria_label(self, value: impl IntoProp) -> Self {
        self.attr("aria-label", value)
    }

    pub fn disabled(self, value: impl IntoBool) -> Self {
        self.bool_prop("disabled", value)
    }

    pub fn child(self, child: impl Widget) -> Self {
        let view = child.into_view();
        backend::current().append_child(self.node, view.node);
        self
    }

    pub fn children<I>(mut self, items: I) -> Self
    where
        I: IntoIterator,
        I::Item: Widget,
    {
        for item in items {
            self = self.child(item);
        }
        self
    }

    // ───────── Voqealar ─────────

    /// Umumiy voqea ishlovchisi.
    pub fn on(self, event: &str, handler: impl FnMut(&Event) + 'static) -> Self {
        let id = events::register(handler);
        on_cleanup(move || events::free(id));
        backend::current().listen(self.node, event, id);
        self
    }

    /// Bosilganda. Ichkaridagi boshqa tugma/maydon bosilsa chaqirilmaydi
    /// ([`Event::claimed`]).
    pub fn on_click(self, mut f: impl FnMut() + 'static) -> Self {
        self.on("click", move |e| {
            if !e.claimed {
                f()
            }
        })
    }

    pub fn on_dblclick(self, mut f: impl FnMut() + 'static) -> Self {
        self.on("dblclick", move |e| {
            if !e.claimed {
                f()
            }
        })
    }

    pub fn on_blur(self, mut f: impl FnMut() + 'static) -> Self {
        self.on("blur", move |_| f())
    }

    /// Har bir kiritishda yangi qiymat bilan.
    pub fn on_input(self, mut f: impl FnMut(String) + 'static) -> Self {
        self.on("input", move |e| f(e.value.clone()))
    }

    /// Klaviatura: tugma nomi bilan (`"Enter"`, `"Escape"`, ...).
    pub fn on_key(self, mut f: impl FnMut(&str) + 'static) -> Self {
        self.on("keydown", move |e| f(&e.key))
    }

    pub fn on_enter(self, mut f: impl FnMut() + 'static) -> Self {
        self.on_key(move |k| {
            if k == "Enter" {
                f()
            }
        })
    }

    pub fn on_escape(self, mut f: impl FnMut() + 'static) -> Self {
        self.on_key(move |k| {
            if k == "Escape" {
                f()
            }
        })
    }

    /// Checkbox holati o'zgarganda.
    pub fn on_toggle(self, mut f: impl FnMut(bool) + 'static) -> Self {
        self.on("change", move |e| f(e.checked))
    }

    /// Element ekranga chiqqach fokus oladi.
    pub fn focused(self) -> Self {
        backend::current().focus(self.node);
        self
    }

    fn finish(self) -> View {
        let El {
            node,
            classes,
            toggles,
        } = self;
        let base = classes.join(" ");
        if toggles.is_empty() {
            if !base.is_empty() {
                backend::current().set_attribute(node, "class", &base);
            }
        } else {
            let mut last: Option<String> = None;
            effect(move || {
                let mut class = base.clone();
                for (name, cond) in &toggles {
                    if cond() {
                        if !class.is_empty() {
                            class.push(' ');
                        }
                        class.push_str(name);
                    }
                }
                if last.as_ref() != Some(&class) {
                    backend::current().set_attribute(node, "class", &class);
                    last = Some(class);
                }
            });
        }
        View::from_node(node)
    }
}

// ───────────────────────────── Widget ─────────────────────────────

impl Widget for View {
    fn into_view(self) -> View {
        self
    }
}

impl Widget for El {
    fn into_view(self) -> View {
        self.finish()
    }
}

impl Widget for &str {
    fn into_view(self) -> View {
        text(self)
    }
}

impl Widget for String {
    fn into_view(self) -> View {
        text(self)
    }
}

impl Widget for &String {
    fn into_view(self) -> View {
        text(self)
    }
}

/// Bo'sh joy egallovchi.
impl Widget for () {
    fn into_view(self) -> View {
        View::from_node(create_node("nur-r"))
    }
}

impl<V: Widget> Widget for Option<V> {
    fn into_view(self) -> View {
        match self {
            Some(v) => v.into_view(),
            None => ().into_view(),
        }
    }
}
