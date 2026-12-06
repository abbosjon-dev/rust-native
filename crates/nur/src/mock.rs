//! # Xotiradagi backend
//!
//! Brauzersiz ishlaydigan to'liq "DOM": UI'ni oddiy `cargo test` bilan
//! testlash va HTML'ni serverda render qilish (SSR) uchun.
//!
//! ```ignore
//! let dom = MockBackend::install();
//! nur::mount("#app", app);
//! let input = dom.by_class("nur-input")[0];
//! dom.input(input, "Non olish");
//! dom.key(input, "Enter");
//! assert_eq!(dom.by_tag("li").len(), 1);
//! ```

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::backend::{self, Backend, LogLevel, NodeId};
use crate::events::{self, Event};

enum Kind {
    Element {
        tag: String,
        attrs: BTreeMap<String, String>,
        props: BTreeMap<String, String>,
        styles: BTreeMap<String, String>,
    },
    Text(String),
}

type Map = BTreeMap<String, String>;

struct Node {
    kind: Kind,
    parent: Option<NodeId>,
    children: Vec<NodeId>,
    listeners: Vec<(String, u32)>,
    released: bool,
}

#[derive(Default)]
struct Dom {
    nodes: Vec<Node>,
    storage: BTreeMap<String, String>,
    stylesheets: Vec<String>,
    logs: Vec<(LogLevel, String)>,
    focused: Option<NodeId>,
    now: u64,
    timers: Vec<(u64, u32)>,
}

impl Dom {
    fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.0 as usize - 1]
    }

    fn node_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[id.0 as usize - 1]
    }

    fn push(&mut self, kind: Kind) -> NodeId {
        self.nodes.push(Node {
            kind,
            parent: None,
            children: Vec::new(),
            listeners: Vec::new(),
            released: false,
        });
        NodeId(self.nodes.len() as u32)
    }

    fn detach(&mut self, child: NodeId) {
        if let Some(parent) = self.node_mut(child).parent.take() {
            self.node_mut(parent).children.retain(|c| *c != child);
        }
    }

    fn element(&mut self, id: NodeId) -> (&mut Map, &mut Map, &mut Map) {
        match &mut self.node_mut(id).kind {
            Kind::Element {
                attrs,
                props,
                styles,
                ..
            } => (attrs, props, styles),
            Kind::Text(_) => panic!("mock: matn tuguniga element amali qo'llandi"),
        }
    }

    fn write_html(&self, id: NodeId, out: &mut String) {
        let node = self.node(id);
        match &node.kind {
            Kind::Text(t) => out.push_str(&escape(t)),
            Kind::Element {
                tag, attrs, styles, ..
            } => {
                out.push('<');
                out.push_str(tag);
                for (k, v) in attrs {
                    out.push_str(&format!(" {k}=\"{}\"", escape(v)));
                }
                if !styles.is_empty() {
                    let css: Vec<String> = styles.iter().map(|(k, v)| format!("{k}:{v}")).collect();
                    out.push_str(&format!(" style=\"{}\"", escape(&css.join(";"))));
                }
                out.push('>');
                if !matches!(tag.as_str(), "input" | "hr" | "br" | "img" | "meta") {
                    for c in &node.children {
                        self.write_html(*c, out);
                    }
                    out.push_str(&format!("</{tag}>"));
                }
            }
        }
    }

    fn collect(&self, id: NodeId, out: &mut Vec<NodeId>) {
        out.push(id);
        for c in &self.node(id).children {
            self.collect(*c, out);
        }
    }

    fn text_of(&self, id: NodeId, out: &mut String) {
        match &self.node(id).kind {
            Kind::Text(t) => out.push_str(t),
            Kind::Element { .. } => {
                for c in &self.node(id).children {
                    self.text_of(*c, out);
                }
            }
        }
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Xotiradagi backend. `#app` ildiz elementi avtomatik yaratiladi.
pub struct MockBackend {
    dom: RefCell<Dom>,
    root: NodeId,
}

impl MockBackend {
    pub fn new() -> Rc<Self> {
        let mut dom = Dom::default();
        let mut attrs = BTreeMap::new();
        attrs.insert("id".to_owned(), "app".to_owned());
        let root = dom.push(Kind::Element {
            tag: "div".to_owned(),
            attrs,
            props: BTreeMap::new(),
            styles: BTreeMap::new(),
        });
        Rc::new(Self {
            dom: RefCell::new(dom),
            root,
        })
    }

    /// Yangi mock yaratib, joriy oqim uchun backend qilib o'rnatadi.
    pub fn install() -> Rc<Self> {
        let mock = Self::new();
        backend::install(mock.clone());
        mock
    }

    pub fn root(&self) -> NodeId {
        self.root
    }

    /// Ildiz ichidagi HTML.
    pub fn html(&self) -> String {
        let dom = self.dom.borrow();
        let mut out = String::new();
        for c in &dom.node(self.root).children {
            dom.write_html(*c, &mut out);
        }
        out
    }

    /// Tugunning matn tarkibi (barcha avlodlari bilan).
    pub fn text(&self, id: NodeId) -> String {
        let mut out = String::new();
        self.dom.borrow().text_of(id, &mut out);
        out
    }

    /// Ildizga ulangan barcha tugunlar (daraxt tartibida).
    fn connected(&self) -> Vec<NodeId> {
        let mut out = Vec::new();
        self.dom.borrow().collect(self.root, &mut out);
        out
    }

    fn find(&self, pred: impl Fn(&str, &BTreeMap<String, String>) -> bool) -> Vec<NodeId> {
        let ids = self.connected();
        let dom = self.dom.borrow();
        ids.into_iter()
            .filter(|id| match &dom.node(*id).kind {
                Kind::Element { tag, attrs, .. } => pred(tag, attrs),
                Kind::Text(_) => false,
            })
            .collect()
    }

    pub fn by_class(&self, class: &str) -> Vec<NodeId> {
        self.find(|_, attrs| {
            attrs
                .get("class")
                .is_some_and(|c| c.split_whitespace().any(|x| x == class))
        })
    }

    pub fn by_attr(&self, name: &str, value: &str) -> Vec<NodeId> {
        self.find(|_, attrs| attrs.get(name).map(String::as_str) == Some(value))
    }

    pub fn by_tag(&self, tag: &str) -> Vec<NodeId> {
        self.find(|t, _| t == tag)
    }

    /// Matni aynan `text` bo'lgan elementlar orasidan eng ichkisi.
    pub fn by_text(&self, text: &str) -> Option<NodeId> {
        self.find(|_, _| true)
            .into_iter()
            .rev()
            .find(|id| self.text(*id).trim() == text)
    }

    pub fn attr(&self, id: NodeId, name: &str) -> Option<String> {
        self.dom.borrow_mut().element(id).0.get(name).cloned()
    }

    pub fn prop(&self, id: NodeId, name: &str) -> Option<String> {
        self.dom.borrow_mut().element(id).1.get(name).cloned()
    }

    pub fn style_of(&self, id: NodeId, name: &str) -> Option<String> {
        self.dom.borrow_mut().element(id).2.get(name).cloned()
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.dom.borrow().focused
    }

    pub fn stylesheets(&self) -> Vec<String> {
        self.dom.borrow().stylesheets.clone()
    }

    pub fn logs(&self) -> Vec<(LogLevel, String)> {
        self.dom.borrow().logs.clone()
    }

    /// Bo'shatilmagan tugunlar soni — xotira oqishini aniqlash uchun.
    pub fn live_nodes(&self) -> usize {
        self.dom
            .borrow()
            .nodes
            .iter()
            .filter(|n| !n.released)
            .count()
    }

    // ───────── Foydalanuvchi harakatlari ─────────

    /// Voqeani tugundan boshlab ota-onalarga qarab (bubbling) yuboradi.
    pub fn fire(&self, id: NodeId, event: &str, data: Event) {
        let callbacks: Vec<u32> = {
            let dom = self.dom.borrow();
            let mut out = Vec::new();
            let mut cur = Some(id);
            while let Some(n) = cur {
                let node = dom.node(n);
                out.extend(
                    node.listeners
                        .iter()
                        .filter(|(e, _)| e == event)
                        .map(|(_, cb)| *cb),
                );
                cur = if matches!(event, "focus" | "blur") {
                    None
                } else {
                    node.parent
                };
            }
            out
        };
        for cb in callbacks {
            events::dispatch(cb, &data);
        }
    }

    /// Vaqtni `ms` ga oldinga suradi va muddati kelgan taymerlarni bajaradi.
    pub fn advance(&self, ms: u64) {
        let target = self.dom.borrow().now + ms;
        loop {
            let due = {
                let mut dom = self.dom.borrow_mut();
                dom.timers.sort_by_key(|t| t.0);
                match dom.timers.first() {
                    Some(&(at, cb)) if at <= target => {
                        dom.timers.remove(0);
                        dom.now = at;
                        Some(cb)
                    }
                    _ => None,
                }
            };
            match due {
                Some(cb) => events::dispatch(cb, &Event::default()),
                None => break,
            }
        }
        self.dom.borrow_mut().now = target;
    }

    pub fn click(&self, id: NodeId) {
        self.fire(id, "click", Event::default());
    }

    pub fn dblclick(&self, id: NodeId) {
        self.fire(id, "dblclick", Event::default());
    }

    pub fn blur(&self, id: NodeId) {
        self.fire(id, "blur", Event::default());
    }

    /// Maydonga matn yozadi (`value` xossasini ham yangilaydi).
    pub fn input(&self, id: NodeId, value: &str) {
        self.dom
            .borrow_mut()
            .element(id)
            .1
            .insert("value".into(), value.into());
        let event = Event {
            value: value.into(),
            ..Event::default()
        };
        self.fire(id, "input", event);
    }

    pub fn key(&self, id: NodeId, key: &str) {
        let value = self.prop(id, "value").unwrap_or_default();
        self.fire(
            id,
            "keydown",
            Event {
                value,
                key: key.into(),
                checked: false,
            },
        );
    }

    /// Checkbox holatini almashtiradi.
    pub fn toggle(&self, id: NodeId) {
        let checked = self.prop(id, "checked").as_deref() != Some("true");
        self.dom
            .borrow_mut()
            .element(id)
            .1
            .insert("checked".into(), checked.to_string());
        self.fire(
            id,
            "change",
            Event {
                checked,
                ..Event::default()
            },
        );
    }
}

impl Backend for MockBackend {
    fn create_element(&self, tag: &str) -> NodeId {
        self.dom.borrow_mut().push(Kind::Element {
            tag: tag.to_owned(),
            attrs: BTreeMap::new(),
            props: BTreeMap::new(),
            styles: BTreeMap::new(),
        })
    }

    fn create_text(&self, text: &str) -> NodeId {
        self.dom.borrow_mut().push(Kind::Text(text.to_owned()))
    }

    fn set_text(&self, node: NodeId, text: &str) {
        if let Kind::Text(t) = &mut self.dom.borrow_mut().node_mut(node).kind {
            *t = text.to_owned();
        }
    }

    fn set_attribute(&self, node: NodeId, name: &str, value: &str) {
        self.dom
            .borrow_mut()
            .element(node)
            .0
            .insert(name.into(), value.into());
    }

    fn remove_attribute(&self, node: NodeId, name: &str) {
        self.dom.borrow_mut().element(node).0.remove(name);
    }

    fn set_property(&self, node: NodeId, name: &str, value: &str) {
        self.dom
            .borrow_mut()
            .element(node)
            .1
            .insert(name.into(), value.into());
    }

    fn set_bool_property(&self, node: NodeId, name: &str, value: bool) {
        self.dom
            .borrow_mut()
            .element(node)
            .1
            .insert(name.into(), value.to_string());
    }

    fn set_style(&self, node: NodeId, name: &str, value: &str) {
        self.dom
            .borrow_mut()
            .element(node)
            .2
            .insert(name.into(), value.into());
    }

    fn append_child(&self, parent: NodeId, child: NodeId) {
        let mut dom = self.dom.borrow_mut();
        dom.detach(child);
        dom.node_mut(child).parent = Some(parent);
        dom.node_mut(parent).children.push(child);
    }

    fn insert_before(&self, parent: NodeId, child: NodeId, before: NodeId) {
        let mut dom = self.dom.borrow_mut();
        dom.detach(child);
        let pos = dom
            .node(parent)
            .children
            .iter()
            .position(|c| *c == before)
            .expect("mock: insert_before — mo'ljal tugun otada yo'q");
        dom.node_mut(child).parent = Some(parent);
        dom.node_mut(parent).children.insert(pos, child);
    }

    fn remove(&self, node: NodeId) {
        self.dom.borrow_mut().detach(node);
    }

    fn listen(&self, node: NodeId, event: &str, callback: u32) {
        self.dom
            .borrow_mut()
            .node_mut(node)
            .listeners
            .push((event.to_owned(), callback));
    }

    fn focus(&self, node: NodeId) {
        self.dom.borrow_mut().focused = Some(node);
    }

    fn release(&self, node: NodeId) {
        let mut dom = self.dom.borrow_mut();
        let n = dom.node_mut(node);
        assert!(!n.released, "mock: tugun ikki marta bo'shatildi");
        n.released = true;
    }

    fn set_timeout(&self, ms: u32, callback: u32) {
        let mut dom = self.dom.borrow_mut();
        let at = dom.now + u64::from(ms);
        dom.timers.push((at, callback));
    }

    fn query(&self, selector: &str) -> Option<NodeId> {
        let id = selector.strip_prefix('#')?;
        self.find(|_, attrs| attrs.get("id").map(String::as_str) == Some(id))
            .first()
            .copied()
    }

    fn add_stylesheet(&self, css: &str) {
        self.dom.borrow_mut().stylesheets.push(css.to_owned());
    }

    fn storage_get(&self, key: &str) -> Option<String> {
        self.dom.borrow().storage.get(key).cloned()
    }

    fn storage_set(&self, key: &str, value: &str) {
        self.dom
            .borrow_mut()
            .storage
            .insert(key.into(), value.into());
    }

    fn log(&self, level: LogLevel, message: &str) {
        self.dom.borrow_mut().logs.push((level, message.to_owned()));
    }
}
