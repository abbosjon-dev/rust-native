//! Native backend ichidagi element daraxti (brauzerdagi DOM o'rnida).

use std::collections::BTreeMap;

use nur::backend::NodeId;

pub enum Kind {
    Element {
        tag: String,
        attrs: BTreeMap<String, String>,
        props: BTreeMap<String, String>,
        /// Inline uslublar (`style="..."` o'rnida), masalan `--nur-i`.
        styles: BTreeMap<String, String>,
    },
    Text(String),
}

pub struct Node {
    pub kind: Kind,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub listeners: Vec<(String, u32)>,
    pub released: bool,
}

#[derive(Default)]
pub struct Dom {
    pub nodes: Vec<Node>,
}

impl Dom {
    pub fn push(&mut self, kind: Kind) -> NodeId {
        let id = NodeId(self.nodes.len() as u32);
        self.nodes.push(Node {
            kind,
            parent: None,
            children: Vec::new(),
            listeners: Vec::new(),
            released: false,
        });
        id
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.0 as usize]
    }

    pub fn node_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[id.0 as usize]
    }

    pub fn detach(&mut self, child: NodeId) {
        if let Some(p) = self.node_mut(child).parent.take() {
            self.node_mut(p).children.retain(|c| *c != child);
        }
    }

    pub fn tag(&self, id: NodeId) -> &str {
        match &self.node(id).kind {
            Kind::Element { tag, .. } => tag,
            Kind::Text(_) => "#text",
        }
    }

    pub fn attr(&self, id: NodeId, name: &str) -> Option<&str> {
        match &self.node(id).kind {
            Kind::Element { attrs, .. } => attrs.get(name).map(String::as_str),
            Kind::Text(_) => None,
        }
    }

    pub fn prop(&self, id: NodeId, name: &str) -> Option<&str> {
        match &self.node(id).kind {
            Kind::Element { props, .. } => props.get(name).map(String::as_str),
            Kind::Text(_) => None,
        }
    }

    pub fn flag(&self, id: NodeId, name: &str) -> bool {
        self.prop(id, name) == Some("true")
            || (self.prop(id, name).is_none() && self.attr(id, name).is_some())
    }

    /// Mantiqiy atributni o'rnatadi/olib tashlaydi (xususiyati bo'lsa — u ham moslanadi).
    pub fn set_flag(&mut self, id: NodeId, name: &str, on: bool) {
        if let Kind::Element { attrs, props, .. } = &mut self.node_mut(id).kind {
            if on {
                attrs.insert(name.into(), String::new());
            } else {
                attrs.remove(name);
            }
            if let Some(p) = props.get_mut(name) {
                *p = on.to_string();
            }
        }
    }

    /// `<details>` ning birinchi `<summary>` bolasi.
    pub fn summary_of(&self, details: NodeId) -> Option<NodeId> {
        self.node(details)
            .children
            .iter()
            .copied()
            .find(|c| self.is_element(*c) && self.tag(*c) == "summary")
    }

    pub fn has_class(&self, id: NodeId, class: &str) -> bool {
        self.attr(id, "class")
            .is_some_and(|c| c.split_ascii_whitespace().any(|x| x == class))
    }

    pub fn inline_styles(&self, id: NodeId) -> Option<&BTreeMap<String, String>> {
        match &self.node(id).kind {
            Kind::Element { styles, .. } => Some(styles),
            Kind::Text(_) => None,
        }
    }

    pub fn is_element(&self, id: NodeId) -> bool {
        matches!(self.node(id).kind, Kind::Element { .. })
    }

    pub fn text(&self, id: NodeId) -> Option<&str> {
        match &self.node(id).kind {
            Kind::Text(t) => Some(t),
            Kind::Element { .. } => None,
        }
    }

    /// Element ichidagi butun matn.
    pub fn text_content(&self, id: NodeId) -> String {
        let mut out = String::new();
        self.collect_text(id, &mut out);
        out
    }

    fn collect_text(&self, id: NodeId, out: &mut String) {
        match &self.node(id).kind {
            Kind::Text(t) => out.push_str(t),
            Kind::Element { .. } => {
                for c in &self.node(id).children {
                    self.collect_text(*c, out);
                }
            }
        }
    }

    /// `id` dan boshlab yuqoriga, shartga mos birinchi element.
    pub fn closest(&self, id: NodeId, f: impl Fn(NodeId) -> bool) -> Option<NodeId> {
        let mut cur = Some(id);
        while let Some(n) = cur {
            if self.is_element(n) && f(n) {
                return Some(n);
            }
            cur = self.node(n).parent;
        }
        None
    }

    pub fn is_ancestor(&self, ancestor: NodeId, mut id: NodeId) -> bool {
        loop {
            if id == ancestor {
                return true;
            }
            match self.node(id).parent {
                Some(p) => id = p,
                None => return false,
            }
        }
    }

    /// Daraxt bo'ylab (oldindan) tartibda barcha elementlar.
    pub fn walk(&self, root: NodeId, out: &mut Vec<NodeId>) {
        out.push(root);
        for c in &self.node(root).children {
            self.walk(*c, out);
        }
    }

    /// Bosiladigan/kiritiladigan element (bosish "o'ziniki" bo'ladigan).
    pub fn is_interactive(&self, id: NodeId) -> bool {
        matches!(
            self.tag(id),
            "button" | "input" | "select" | "textarea" | "a" | "label"
        ) || self.attr(id, "role").is_some_and(|r| {
            matches!(
                r,
                "button" | "checkbox" | "switch" | "tab" | "menuitem" | "link"
            )
        })
    }

    /// Klaviatura bilan fokuslanadigan element.
    pub fn is_focusable(&self, id: NodeId) -> bool {
        if !self.is_element(id) || self.flag(id, "disabled") {
            return false;
        }
        match self.attr(id, "tabindex") {
            Some(t) => !t.starts_with('-'),
            None => matches!(
                self.tag(id),
                "button" | "input" | "select" | "textarea" | "a" | "summary"
            ),
        }
    }
}
