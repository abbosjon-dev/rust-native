//! # CSS: parser, selektorlar va kaskad (Nur mavzusi uchun yetarli qism)
//!
//! Qo'llab-quvvatlanadi:
//! - selektorlar: `tag`, `*`, `.class`, `#id`, `[attr]`, `[attr=v]` (`^= $= *= ~=`),
//!   birikmalar ` `, `>`, `+`, `~`;
//! - psevdo-klasslar: `:hover :active :focus :focus-visible :focus-within :disabled
//!   :enabled :checked :first-child :last-child :root :empty :not() :is() :where()
//!   :has() :nth-child() :nth-last-child() :nth-of-type() :first/last/only-of-type
//!   :only-child :any-link :placeholder-shown :required :optional :read-only :read-write`;
//! - `::placeholder` (faqat rang); boshqa psevdo-elementlar e'tiborsiz qoldiriladi;
//! - `@media` (`prefers-color-scheme`, `prefers-reduced-motion`, `min/max-width/height`,
//!   `orientation`, `aspect-ratio`, `hover`, `pointer`, oraliq yozuvi `(width >= 600px)`,
//!   `not`/`only`, vergul bilan "yoki"), `@keyframes`;
//! - o'ziga xoslik (specificity), tartib, `!important`, inline uslublar.

use std::collections::HashMap;

use nur::backend::NodeId;

use crate::dom::Dom;

#[derive(Clone, Debug)]
pub struct Decl {
    pub name: String,
    pub value: String,
    pub important: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Comb {
    Descendant,
    Child,
    Next,
    Sibling,
}

#[derive(Clone, Debug, PartialEq)]
enum AttrOp {
    Exists,
    Eq(String),
    Prefix(String),
    Suffix(String),
    Contains(String),
    Word(String),
}

#[derive(Clone, Debug, PartialEq)]
enum Pseudo {
    Hover,
    Active,
    Focus,
    FocusVisible,
    FocusWithin,
    Disabled,
    Enabled,
    Checked,
    FirstChild,
    LastChild,
    Root,
    Empty,
    Not(Vec<Compound>),
    Is(Vec<Compound>),
    /// `:where()` — `:is()` kabi, lekin aniqligi 0.
    Where(Vec<Compound>),
    /// `:has()` — avlodlardan (yoki `>` bilan — bolalardan) biri mos kelsa.
    Has(Vec<Compound>, bool),
    /// `:nth-child(an+b)` va oilasi: `of_type` — faqat shu tegli qo'shnilar,
    /// `last` — oxiridan sanaladi.
    Nth {
        a: i32,
        b: i32,
        of_type: bool,
        last: bool,
    },
    /// `:only-child` / `:only-of-type`.
    Only(bool),
    AnyLink,
    PlaceholderShown,
    Required,
    Optional,
    ReadOnly,
    ReadWrite,
    /// `:valid` (true) / `:invalid` (false) — form maydonlari, `<form>`, `<fieldset>`.
    Valid(bool),
    /// `:in-range` (true) / `:out-of-range` (false).
    InRange(bool),
    Indeterminate,
    Default,
    /// `:lang(uz)` — eng yaqin `lang` atributi (prefiks bo'yicha).
    Lang(String),
    /// `:dir(rtl)` — eng yaqin `dir` atributi.
    Dir(bool),
    /// `:open` — ochiq `<details>`/`<dialog>`.
    Open,
    /// `:popover-open`.
    PopoverOpen,
    Target,
    Never,
}

/// `an+b` ifodasi: `odd`, `even`, `3`, `n`, `-n+3`, `2n+1`, `2n - 1`.
fn parse_nth(arg: &str) -> Option<(i32, i32)> {
    let v: String = arg
        .split(" of ")
        .next()?
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();
    match v.as_str() {
        "odd" => return Some((2, 1)),
        "even" => return Some((2, 0)),
        _ => {}
    }
    let Some(n) = v.find('n') else {
        return Some((0, v.parse().ok()?));
    };
    let a = match &v[..n] {
        "" | "+" => 1,
        "-" => -1,
        x => x.parse().ok()?,
    };
    let rest = &v[n + 1..];
    let b = if rest.is_empty() {
        0
    } else {
        rest.strip_prefix('+').unwrap_or(rest).parse().ok()?
    };
    Some((a, b))
}

/// 1 dan boshlangan o'rin `pos` `an+b` ga mosmi (n ≥ 0).
fn nth_matches(a: i32, b: i32, pos: i32) -> bool {
    if a == 0 {
        return pos == b;
    }
    let d = pos - b;
    d % a == 0 && d / a >= 0
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Compound {
    tag: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
    attrs: Vec<(String, AttrOp)>,
    pseudos: Vec<Pseudo>,
}

#[derive(Clone, Debug)]
struct Selector {
    /// O'ngdan chapga: `parts[0]` — elementning o'zi, `parts[i].1` — chapdagi bilan aloqa.
    parts: Vec<(Compound, Comb)>,
    pseudo_element: Option<String>,
    specificity: u32,
}

struct Rule {
    selector: Selector,
    order: u32,
    /// Kaskad qatlami (`@layer`): kichigi kuchsizroq; qatlamsiz — `u16::MAX`.
    layer: u16,
    decls: std::rc::Rc<Vec<Decl>>,
    /// `@container [nom] (shart)` ichidagi qoida: (konteyner nomi, shart).
    container: Option<std::rc::Rc<(Option<String>, String)>>,
    /// `@scope (ildiz) to (chegara)` ichidagi qoida.
    scope: Option<std::rc::Rc<Scope>>,
    /// `@starting-style` ichidagi qoida (faqat element paydo bo'lgan kadrda).
    starting: bool,
}

/// `@scope`: ildiz selektorlari va ixtiyoriy pastki chegara.
struct Scope {
    root: Vec<Selector>,
    limit: Vec<Selector>,
    /// `:scope` o'rniga qo'yiladigan matn (`:is(ildiz)`).
    root_text: String,
}

/// `@keyframes` nomi → kalit kadrlar (ulush 0..1 va e'lonlar), ulush bo'yicha tartiblangan.
pub type Keyframes = HashMap<String, Vec<(f32, Vec<Decl>)>>;

/// Uslublar to'plami (bir nechta `add_stylesheet` birlashadi).
#[derive(Default)]
pub struct Sheet {
    pub keyframes: Keyframes,
    rules: Vec<Rule>,
    by_class: HashMap<String, Vec<usize>>,
    by_tag: HashMap<String, Vec<usize>>,
    other: Vec<usize>,
    /// `@layer` nomlari — e'lon tartibida.
    layers: Vec<String>,
    /// Qoidalarda uchragan psevdo-elementlar (`marker`, `first-letter`…).
    pseudos: Vec<String>,
    /// Parse paytida joriy `@container` sharti.
    cur_container: Option<std::rc::Rc<(Option<String>, String)>>,
    /// Parse paytida joriy `@scope`.
    cur_scope: Option<std::rc::Rc<Scope>>,
    /// Parse paytida `@starting-style` ichida.
    cur_starting: bool,
    /// Kamida bitta `@starting-style` qoidasi bor.
    has_starting: bool,
    /// Kamida bitta `@container` qoidasi bor.
    containers: bool,
}

/// Konteyner o'lchamlari (oxirgi layoutdan): tugun → (nomlar, kontent eni, bo'yi).
pub type Containers = HashMap<NodeId, (Vec<String>, f32, f32)>;

/// Selektorlarni tekshirish uchun joriy holat.
pub struct State<'a> {
    pub dom: &'a Dom,
    pub hover: &'a [NodeId],
    pub active: Option<NodeId>,
    pub focus: Option<NodeId>,
    pub focus_visible: bool,
    pub root: NodeId,
    /// `:target` — oxirgi bosilgan `#id` havolasining elementi.
    pub target: Option<NodeId>,
    /// `@container` so'rovlari uchun konteyner o'lchamlari.
    pub containers: Option<&'a Containers>,
}

/// Media so'rovlari uchun muhit.
#[derive(Clone, Copy)]
pub struct Media {
    pub dark: bool,
    pub width: f32,
    pub height: f32,
    /// `prefers-reduced-motion: reduce`.
    pub reduced_motion: bool,
}

impl Sheet {
    pub fn add(&mut self, css: &str, media: Media) {
        let css = strip_comments(css);
        self.parse_block(&css, media);
    }

    fn parse_block(&mut self, css: &str, media: Media) {
        self.parse_rules(css, media, u16::MAX);
    }

    /// `@layer` nomi → qatlam raqami (birinchi e'lon tartibida).
    fn layer_index(&mut self, name: &str) -> u16 {
        let name = name.trim();
        if let Some(i) = self.layers.iter().position(|l| l == name) {
            return i as u16;
        }
        self.layers.push(name.to_owned());
        (self.layers.len() - 1) as u16
    }

    fn parse_rules(&mut self, css: &str, media: Media, layer: u16) {
        let b = css.as_bytes();
        let mut i = 0;
        while i < b.len() {
            let Some(open) = find_unquoted(css, i, b'{') else {
                // Oxiridagi `@layer a, b;` kabi bayonotlar.
                self.statements(&css[i..]);
                break;
            };
            // `{` dan oldingi `;` bilan tugagan at-qoidalar (`@import`, `@layer a, b;`).
            let mut start = i;
            while let Some(semi) = find_unquoted(css, start, b';').filter(|s| *s < open) {
                self.statements(&css[start..semi]);
                start = semi + 1;
            }
            let prelude = css[start..open].trim();
            let close = matching_brace(css, open);
            let body = &css[open + 1..close.min(css.len())];
            i = close + 1;
            if let Some(at) = prelude.strip_prefix('@') {
                if let Some(q) = at.strip_prefix("media") {
                    if media_matches(q, media) {
                        self.parse_rules(body, media, layer);
                    }
                } else if let Some(q) = at.strip_prefix("supports") {
                    if supports(q) {
                        self.parse_rules(body, media, layer);
                    }
                } else if let Some(q) = at.strip_prefix("container") {
                    let saved = self.cur_container.replace(container_prelude(q));
                    self.containers = true;
                    self.parse_rules(body, media, layer);
                    self.cur_container = saved;
                } else if at.trim() == "starting-style" {
                    let saved = self.cur_starting;
                    self.cur_starting = true;
                    self.has_starting = true;
                    self.parse_rules(body, media, layer);
                    self.cur_starting = saved;
                } else if let Some(q) = at.strip_prefix("scope") {
                    let saved = self.cur_scope.clone();
                    if let Some(sc) = scope_prelude(q) {
                        self.cur_scope = Some(std::rc::Rc::new(sc));
                    }
                    self.parse_rules(body, media, layer);
                    self.cur_scope = saved;
                } else if let Some(name) = at.strip_prefix("layer") {
                    let name = if name.trim().is_empty() {
                        format!("#anon{}", self.layers.len())
                    } else {
                        name.trim().to_owned()
                    };
                    let l = self.layer_index(&name);
                    self.parse_rules(body, media, l);
                } else if let Some(name) = at
                    .strip_prefix("keyframes")
                    .or_else(|| at.strip_prefix("-webkit-keyframes"))
                {
                    self.keyframes
                        .insert(name.trim().to_owned(), parse_keyframes(body));
                }
                if at.trim() == "font-face" {
                    font_face(body);
                } else if let Some(name) = at.strip_prefix("counter-style") {
                    let decls = parse_decls(body);
                    let get = |n: &str| {
                        decls
                            .iter()
                            .rev()
                            .find(|d| d.name == n)
                            .map(|d| d.value.trim().to_owned())
                    };
                    crate::style::register_counter_style(name.trim(), &get);
                } else if let Some(name) = at.strip_prefix("property") {
                    let name = name.trim();
                    let decls = parse_decls(body);
                    let get = |n: &str| {
                        decls
                            .iter()
                            .rev()
                            .find(|d| d.name == n)
                            .map(|d| d.value.trim())
                    };
                    if name.starts_with("--")
                        && let Some(init) = get("initial-value")
                    {
                        let inherits = get("inherits") != Some("false");
                        crate::style::register_property(name, init, inherits);
                    }
                }
                // Boshqalari — o'tkazib yuboriladi.
                continue;
            }
            self.style_rule(prelude, body, media, layer);
        }
    }

    /// `;` bilan tugaydigan at-qoidalar: `@layer a, b` — qatlamlar tartibini e'lon qiladi.
    fn statements(&mut self, text: &str) {
        for st in split_top(text, b';') {
            if let Some(names) = st.trim().strip_prefix("@layer") {
                for n in names.split(',') {
                    if !n.trim().is_empty() {
                        self.layer_index(n);
                    }
                }
            }
        }
    }

    /// Uslub qoidasi; tanasida ichma-ich qoidalar bo'lishi mumkin (CSS nesting, `&`).
    fn style_rule(&mut self, prelude: &str, body: &str, media: Media, layer: u16) {
        let (decl_text, nested) = split_nested(body);
        let decls = std::rc::Rc::new(parse_decls(&decl_text));
        if decls.iter().any(|d| d.name.starts_with("container")) {
            // `cq*` birliklari uchun ham konteyner o'lchamlari kerak.
            self.containers = true;
        }
        for (inner_prelude, inner_body) in nested {
            let inner_prelude = inner_prelude.trim();
            if let Some(at) = inner_prelude.strip_prefix('@') {
                // Qoida ichidagi `@container` — shu selektor, konteyner sharti bilan.
                if let Some(q) = at.strip_prefix("container") {
                    let saved = self.cur_container.replace(container_prelude(q));
                    self.containers = true;
                    self.style_rule(prelude, &inner_body, media, layer);
                    self.cur_container = saved;
                    continue;
                }
                // Qoida ichidagi `@media`/`@supports` — shu selektor uchun.
                let ok = if let Some(q) = at.strip_prefix("media") {
                    media_matches(q, media)
                } else if let Some(q) = at.strip_prefix("supports") {
                    supports(q)
                } else {
                    false
                };
                if ok {
                    self.style_rule(prelude, &inner_body, media, layer);
                }
                continue;
            }
            let resolved = nest_selector(prelude, inner_prelude);
            self.style_rule(&resolved, &inner_body, media, layer);
        }
        if decls.is_empty() {
            return;
        }
        for sel in split_top(prelude, b',') {
            let scoped;
            let sel = match &self.cur_scope {
                Some(sc) if sel.contains(":scope") => {
                    scoped = sel.replace(":scope", &sc.root_text);
                    scoped.as_str()
                }
                _ => sel,
            };
            let Some(selector) = parse_selector(sel.trim()) else {
                continue;
            };
            if matches!(
                selector.pseudo_element.as_deref(),
                Some(p) if !matches!(
                    p,
                    "placeholder"
                        | "selection"
                        | "marker"
                        | "first-letter"
                        | "first-line"
                        | "backdrop"
                        | "before"
                        | "after"
                        | "-webkit-slider-thumb"
                        | "-webkit-slider-runnable-track"
                )
            ) {
                continue;
            }
            let idx = self.rules.len();
            if let Some(p) = &selector.pseudo_element
                && !self.pseudos.contains(p)
            {
                self.pseudos.push(p.clone());
            }
            let key = &selector.parts[0].0;
            if let Some(c) = key.classes.first() {
                self.by_class.entry(c.clone()).or_default().push(idx);
            } else if let Some(t) = &key.tag {
                self.by_tag.entry(t.clone()).or_default().push(idx);
            } else {
                self.other.push(idx);
            }
            self.rules.push(Rule {
                selector,
                order: idx as u32,
                layer,
                decls: decls.clone(),
                container: self.cur_container.clone(),
                scope: self.cur_scope.clone(),
                starting: self.cur_starting,
            });
        }
    }

    /// `@container` qoidalari bormi (bo'lsa — layoutdan keyin o'lchamlar tekshiriladi).
    pub fn uses_containers(&self) -> bool {
        self.containers
    }

    /// Shu psevdo-element uchun biror qoida bormi (arzon oldindan tekshiruv).
    pub fn has_pseudo(&self, name: &str) -> bool {
        self.pseudos.iter().any(|p| p == name)
    }

    /// Elementga mos e'lonlar, kaskad tartibida (oxirgisi g'olib).
    pub fn matching(&self, st: &State, id: NodeId, pseudo: Option<&str>) -> Vec<Decl> {
        self.matching_with(st, id, pseudo, false)
    }

    /// `@starting-style` qoidalari bormi.
    pub fn has_starting(&self) -> bool {
        self.has_starting
    }

    /// Elementga mos `@starting-style` qoidasi bo'lsa — boshlang'ich e'lonlar
    /// (oddiy qoidalar bilan birga kaskadlangan).
    pub fn starting(&self, st: &State, id: NodeId) -> Option<Vec<Decl>> {
        let any = self.rules.iter().any(|r| {
            r.starting
                && r.selector.pseudo_element.is_none()
                && matches_selector(st, id, &r.selector)
        });
        any.then(|| self.matching_with(st, id, None, true))
    }

    fn matching_with(
        &self,
        st: &State,
        id: NodeId,
        pseudo: Option<&str>,
        starting: bool,
    ) -> Vec<Decl> {
        let dom = st.dom;
        let mut candidates: Vec<usize> = self.other.clone();
        if let Some(t) = self.by_tag.get(dom.tag(id)) {
            candidates.extend(t);
        }
        if let Some(class) = dom.attr(id, "class") {
            for c in class.split_ascii_whitespace() {
                if let Some(r) = self.by_class.get(c) {
                    candidates.extend(r);
                }
            }
        }
        candidates.sort_unstable();
        candidates.dedup();
        let mut hits: Vec<&Rule> = candidates
            .into_iter()
            .map(|i| &self.rules[i])
            .filter(|r| r.selector.pseudo_element.as_deref() == pseudo)
            .filter(|r| !r.starting || starting)
            .filter(|r| {
                r.container
                    .as_deref()
                    .is_none_or(|c| container_ok(st, id, c))
            })
            .filter(|r| r.scope.as_deref().is_none_or(|sc| in_scope(st, id, sc)))
            .filter(|r| matches_selector(st, id, &r.selector))
            .collect();
        // Qatlam (keyingisi kuchli, qatlamsiz — eng kuchli), so'ng aniqlik, so'ng tartib.
        hits.sort_by_key(|r| (r.layer, r.selector.specificity, r.order));
        let mut normal = Vec::new();
        let mut important: Vec<(u16, Decl)> = Vec::new();
        for r in hits {
            for d in r.decls.iter() {
                if d.important {
                    important.push((r.layer, d.clone()));
                } else {
                    normal.push(d.clone());
                }
            }
        }
        // `!important`: qatlamlar teskari — oldingi qatlam kuchliroq.
        important.sort_by_key(|(l, _)| std::cmp::Reverse(*l));
        normal.extend(important.into_iter().map(|(_, d)| d));
        normal
    }
}

/// Qoida tanasi: e'lonlar matni va ichma-ich bloklar (prelude, tana).
fn split_nested(body: &str) -> (String, Vec<(String, String)>) {
    let mut decls = String::new();
    let mut nested = Vec::new();
    let mut i = 0;
    let b = body.as_bytes();
    while i < b.len() {
        let open = find_unquoted(body, i, b'{');
        let semi = find_unquoted(body, i, b';');
        match (open, semi) {
            (Some(o), s) if s.is_none_or(|s| o < s) => {
                let close = matching_brace(body, o);
                nested.push((
                    body[i..o].to_owned(),
                    body[o + 1..close.min(body.len())].to_owned(),
                ));
                i = close + 1;
            }
            (_, Some(s)) => {
                decls.push_str(&body[i..=s]);
                i = s + 1;
            }
            _ => {
                decls.push_str(&body[i..]);
                break;
            }
        }
    }
    (decls, nested)
}

/// Ichma-ich selektor: `&` — ota selektor(lar); `&` siz — avlod (`ota ichki`).
fn nest_selector(parent: &str, inner: &str) -> String {
    let mut out = Vec::new();
    for p in split_top(parent, b',') {
        for c in split_top(inner, b',') {
            let (p, c) = (p.trim(), c.trim());
            out.push(if c.contains('&') {
                c.replace('&', p)
            } else {
                format!("{p} {c}")
            });
        }
    }
    out.join(", ")
}

/// `@scope (.a, .b) to (.c)` boshi. Ildizsiz `@scope` — cheklovsiz.
fn scope_prelude(q: &str) -> Option<Scope> {
    let q = q.trim();
    let paren = |s: &str| -> Option<(String, usize)> {
        let s0 = s.find('(')?;
        let mut depth = 0;
        for (i, c) in s.char_indices().skip(s0) {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some((s[s0 + 1..i].trim().to_owned(), i + 1));
                    }
                }
                _ => {}
            }
        }
        None
    };
    let (root, end) = paren(q)?;
    let rest = q[end..].trim_start();
    let limit = rest
        .strip_prefix("to")
        .and_then(paren)
        .map(|(l, _)| l)
        .unwrap_or_default();
    let list = |s: &str| -> Vec<Selector> {
        split_top(s, b',')
            .iter()
            .filter_map(|x| parse_selector(x.trim()))
            .collect()
    };
    let root_sels = list(&root);
    (!root_sels.is_empty()).then(|| Scope {
        root: root_sels,
        limit: list(&limit),
        root_text: format!(":is({root})"),
    })
}

/// Element `@scope` ichidami: o'zi yoki ajdodi ildiz, oradagi hech biri chegara emas.
fn in_scope(st: &State, id: NodeId, sc: &Scope) -> bool {
    let mut cur = Some(id);
    while let Some(n) = cur {
        if sc.root.iter().any(|s| matches_selector(st, n, s)) {
            return true;
        }
        if sc.limit.iter().any(|s| matches_selector(st, n, s)) {
            return false;
        }
        cur = st.dom.node(n).parent;
    }
    false
}

/// `@container` boshi: ixtiyoriy nom va shart (`card (min-width: 400px)`).
fn container_prelude(q: &str) -> std::rc::Rc<(Option<String>, String)> {
    let q = q.trim();
    let named = !q.starts_with('(') && !q.starts_with("not ") && !q.starts_with("style(");
    let (name, cond) = match q.split_once(char::is_whitespace) {
        Some((n, rest)) if named => (Some(n.to_owned()), rest.trim().to_owned()),
        _ if named && !q.is_empty() => (Some(q.to_owned()), String::new()),
        _ => (None, q.to_owned()),
    };
    std::rc::Rc::new((name, cond))
}

/// Eng yaqin mos konteyner (ota-bobolar orasida) o'lchami shartga mosmi.
fn container_ok(st: &State, id: NodeId, (name, cond): &(Option<String>, String)) -> bool {
    let Some(map) = st.containers else {
        return false;
    };
    let mut cur = st.dom.node(id).parent;
    while let Some(a) = cur {
        if let Some((names, w, h)) = map.get(&a)
            && name.as_ref().is_none_or(|n| names.contains(n))
        {
            return cond.is_empty()
                || media_matches(
                    cond,
                    Media {
                        dark: false,
                        width: *w,
                        height: *h,
                        reduced_motion: false,
                    },
                );
        }
        cur = st.dom.node(a).parent;
    }
    false
}

/// `@supports` sharti: `(xossa: qiymat)`, `not`, `and`, `or`, `selector(...)`.
fn supports(q: &str) -> bool {
    let q = q.trim();
    if let Some(rest) = q
        .strip_prefix("not ")
        .or_else(|| q.strip_prefix("not(").map(|_| &q[3..]))
    {
        return !supports(rest);
    }
    // Yuqori darajadagi `or` / `and`.
    let words = split_top_words(q);
    if words.len() > 1 {
        let mut parts = Vec::new();
        let mut ops = Vec::new();
        for w in words {
            if w == "or" || w == "and" {
                ops.push(w);
            } else {
                parts.push(w);
            }
        }
        let vals: Vec<bool> = parts.iter().map(|p| supports(p)).collect();
        return if ops.iter().any(|o| o == "or") {
            vals.iter().any(|v| *v)
        } else {
            vals.iter().all(|v| *v)
        };
    }
    if let Some(sel) = q
        .strip_prefix("selector(")
        .and_then(|s| s.strip_suffix(')'))
    {
        return parse_selector(sel.trim()).is_some();
    }
    let Some(inner) = q.strip_prefix('(').and_then(|s| s.strip_suffix(')')) else {
        return false;
    };
    let inner = inner.trim();
    if inner.starts_with('(') || inner.starts_with("not ") || inner.starts_with("selector(") {
        return supports(inner);
    }
    match inner.split_once(':') {
        Some((name, value)) => {
            crate::style::is_supported(name.trim().to_ascii_lowercase().as_str())
                && !value.trim().is_empty()
        }
        None => false,
    }
}

/// Qavs tashqarisidagi bo'shliqlar bo'yicha bo'laklar.
fn split_top_words(q: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0;
    for c in q.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if c.is_whitespace() && depth == 0 {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        rest = rest[start + 2..]
            .find("*/")
            .map_or("", |e| &rest[start + 2 + e + 2..]);
    }
    out.push_str(rest);
    out
}

/// Qo'shtirnoq va qavslardan tashqaridagi birinchi `ch`.
fn find_unquoted(s: &str, from: usize, ch: u8) -> Option<usize> {
    let b = s.as_bytes();
    let mut quote = 0u8;
    let mut depth = 0i32;
    let mut i = from;
    while i < b.len() {
        let c = b[i];
        if quote != 0 {
            if c == b'\\' {
                i += 1;
            } else if c == quote {
                quote = 0;
            }
        } else if c == ch && depth <= 0 {
            return Some(i);
        } else if c == b'"' || c == b'\'' {
            quote = c;
        } else if c == b'(' {
            depth += 1;
        } else if c == b')' {
            depth -= 1;
        }
        i += 1;
    }
    None
}

fn matching_brace(s: &str, open: usize) -> usize {
    let b = s.as_bytes();
    let mut depth = 0;
    let mut quote = 0u8;
    let mut i = open;
    while i < b.len() {
        let c = b[i];
        if quote != 0 {
            if c == b'\\' {
                i += 1;
            } else if c == quote {
                quote = 0;
            }
        } else if c == b'"' || c == b'\'' {
            quote = c;
        } else if c == b'{' {
            depth += 1;
        } else if c == b'}' {
            depth -= 1;
            if depth == 0 {
                return i;
            }
        }
        i += 1;
    }
    b.len()
}

/// Qavs va qo'shtirnoqdan tashqarida `sep` bo'yicha bo'ladi.
pub fn split_top(s: &str, sep: u8) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    while let Some(i) = find_unquoted(s, start, sep) {
        out.push(&s[start..i]);
        start = i + 1;
    }
    out.push(&s[start..]);
    out
}

fn parse_decls(body: &str) -> Vec<Decl> {
    split_top(body, b';')
        .into_iter()
        .filter_map(|d| {
            let colon = d.find(':')?;
            let name = d[..colon].trim().to_ascii_lowercase();
            let mut value = d[colon + 1..].trim();
            let important = value.ends_with("!important");
            if important {
                value = value.trim_end_matches("!important").trim();
            }
            (!name.is_empty()).then(|| Decl {
                name,
                value: value.to_owned(),
                important,
            })
        })
        .collect()
}

fn parse_keyframes(css: &str) -> Vec<(f32, Vec<Decl>)> {
    let mut frames = Vec::new();
    let mut i = 0;
    while let Some(open) = find_unquoted(css, i, b'{') {
        let close = matching_brace(css, open);
        let decls = parse_decls(&css[open + 1..close.min(css.len())]);
        for sel in css[i..open].split(',') {
            let offset = match sel.trim() {
                "from" => Some(0.0),
                "to" => Some(1.0),
                p => p
                    .strip_suffix('%')
                    .and_then(|v| v.trim().parse::<f32>().ok())
                    .map(|v| v / 100.0),
            };
            if let Some(o) = offset {
                frames.push((o, decls.clone()));
            }
        }
        i = close + 1;
    }
    frames.sort_by(|a, b| a.0.total_cmp(&b.0));
    frames
}

fn media_matches(q: &str, m: Media) -> bool {
    // Vergul — "yoki"; har biri `[not|only] [tur] and (shart) and ...`.
    split_top(q, b',')
        .into_iter()
        .any(|one| media_one(one.trim(), m))
}

fn media_one(q: &str, m: Media) -> bool {
    let q = q.to_ascii_lowercase();
    let (negate, q) = match q.strip_prefix("not ") {
        Some(r) => (true, r.trim().to_owned()),
        None => (
            false,
            q.strip_prefix("only ").unwrap_or(&q).trim().to_owned(),
        ),
    };
    let ok = split_and(&q).iter().all(|part| {
        let part = part.trim();
        match part {
            "" | "screen" | "all" => return true,
            "print" | "speech" => return false,
            _ => {}
        }
        let inner = part.trim_start_matches('(').trim_end_matches(')').trim();
        if let Some(rest) = inner.strip_prefix("not ") {
            return !media_feature(rest.trim().trim_matches(|c| c == '(' || c == ')'), m);
        }
        media_feature(inner, m)
    });
    ok != negate
}

/// `and` bo'yicha ajratadi (qavs ichidagilarga tegmaydi).
fn split_and(q: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut depth = 0;
    let words: Vec<&str> = q.split_whitespace().collect();
    for w in words {
        if w == "and" && depth == 0 {
            out.push(String::new());
            continue;
        }
        depth += w.matches('(').count() as i32 - w.matches(')').count() as i32;
        let cur = out.last_mut().unwrap();
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(w);
    }
    out
}

/// Media uzunligi: px, em/rem (16px).
fn media_len(v: &str) -> Option<f32> {
    let v = v.trim();
    if let Some(n) = v.strip_suffix("rem").or_else(|| v.strip_suffix("em")) {
        return n.trim().parse::<f32>().ok().map(|x| x * 16.0);
    }
    v.trim_end_matches("px").trim().parse().ok()
}

fn media_feature(f: &str, m: Media) -> bool {
    let f = f.replace(' ', "");
    // Oraliq yozuvi: `width>=600px`, `400px<=width<=800px`.
    for op in ["<=", ">=", "<", ">"] {
        if f.contains(op) && !f.contains(':') {
            return media_range(&f, m);
        }
    }
    let (k, v) = match f.split_once(':') {
        Some(kv) => kv,
        // Faqat nom: `(hover)`, `(color)` — qiymati "yo'q emas".
        None => (f.as_str(), ""),
    };
    let size = |name: &str| if name == "width" { m.width } else { m.height };
    match k {
        "prefers-color-scheme" => (v == "dark") == m.dark,
        "prefers-reduced-motion" if v.is_empty() => m.reduced_motion,
        "prefers-reduced-motion" => (v == "reduce") == m.reduced_motion,
        "prefers-contrast" | "forced-colors" | "inverted-colors" => {
            v == "no-preference" || v == "none"
        }
        "max-width" | "max-height" => media_len(v).is_some_and(|x| size(&k[4..]) <= x),
        "min-width" | "min-height" => media_len(v).is_some_and(|x| size(&k[4..]) >= x),
        "width" | "height" => {
            v.is_empty() || media_len(v).is_some_and(|x| (size(k) - x).abs() < 0.5)
        }
        "orientation" => (v == "portrait") == (m.height >= m.width),
        "aspect-ratio" | "min-aspect-ratio" | "max-aspect-ratio" => {
            let Some((a, b)) = v.split_once('/') else {
                return false;
            };
            let (Ok(a), Ok(b)) = (a.parse::<f32>(), b.parse::<f32>()) else {
                return false;
            };
            let (r, want) = (m.width / m.height.max(1.0), a / b.max(1e-6));
            match k {
                "min-aspect-ratio" => r >= want,
                "max-aspect-ratio" => r <= want,
                _ => (r - want).abs() < 0.01,
            }
        }
        "hover" | "any-hover" => v.is_empty() || v == "hover",
        "pointer" | "any-pointer" => v.is_empty() || v == "fine",
        "color" | "grid" => k == "color",
        "display-mode" => v == "standalone",
        _ => false,
    }
}

/// `width >= 600px`, `600px <= width`, `400px <= width < 800px`.
fn media_range(f: &str, m: Media) -> bool {
    // Bo'laklar va operatorlar ketma-ketligi.
    let mut parts: Vec<String> = Vec::new();
    let mut ops: Vec<&str> = Vec::new();
    let mut rest = f;
    while !rest.is_empty() {
        let next = ["<=", ">=", "<", ">", "="]
            .iter()
            .filter_map(|op| rest.find(op).map(|i| (i, *op)))
            .min_by_key(|(i, op)| (*i, std::cmp::Reverse(op.len())));
        match next {
            Some((i, op)) => {
                parts.push(rest[..i].to_owned());
                ops.push(op);
                rest = &rest[i + op.len()..];
            }
            None => {
                parts.push(rest.to_owned());
                rest = "";
            }
        }
    }
    let val = |p: &str| -> Option<f32> {
        match p {
            "width" => Some(m.width),
            "height" => Some(m.height),
            _ => media_len(p),
        }
    };
    ops.iter().enumerate().all(|(i, op)| {
        let (Some(a), Some(b)) = (val(&parts[i]), parts.get(i + 1).and_then(|p| val(p))) else {
            return false;
        };
        match *op {
            "<=" => a <= b,
            ">=" => a >= b,
            "<" => a < b,
            ">" => a > b,
            _ => (a - b).abs() < 0.5,
        }
    })
}

fn ident_end(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && (b[i].is_ascii_alphanumeric() || matches!(b[i], b'-' | b'_' | b'\\')) {
        i += 1;
    }
    i
}

fn parse_selector(s: &str) -> Option<Selector> {
    let b = s.as_bytes();
    let mut parts: Vec<(Compound, Comb)> = Vec::new();
    let mut cur = Compound::default();
    let mut pending = Comb::Descendant;
    let mut pseudo_element = None;
    let mut has_cur = false;
    let mut i = 0;
    let push = |parts: &mut Vec<(Compound, Comb)>, cur: &mut Compound, comb: Comb| {
        parts.push((std::mem::take(cur), comb));
    };
    while i < b.len() {
        let c = b[i];
        match c {
            b' ' | b'>' | b'+' | b'~' => {
                let mut comb = Comb::Descendant;
                while i < b.len() && matches!(b[i], b' ' | b'>' | b'+' | b'~') {
                    match b[i] {
                        b'>' => comb = Comb::Child,
                        b'+' => comb = Comb::Next,
                        b'~' => comb = Comb::Sibling,
                        _ => {}
                    }
                    i += 1;
                }
                if has_cur {
                    push(&mut parts, &mut cur, pending);
                    has_cur = false;
                }
                pending = comb;
                continue;
            }
            b'*' => {
                has_cur = true;
                i += 1;
            }
            b'.' => {
                let e = ident_end(b, i + 1);
                cur.classes.push(s[i + 1..e].replace('\\', ""));
                has_cur = true;
                i = e;
            }
            b'#' => {
                let e = ident_end(b, i + 1);
                cur.id = Some(s[i + 1..e].to_owned());
                has_cur = true;
                i = e;
            }
            b'[' => {
                let close = s[i..].find(']')? + i;
                cur.attrs.push(parse_attr(&s[i + 1..close]));
                has_cur = true;
                i = close + 1;
            }
            b':' => {
                if b.get(i + 1) == Some(&b':') {
                    let e = ident_end(b, i + 2);
                    pseudo_element = Some(s[i + 2..e].to_owned());
                    i = e;
                    continue;
                }
                let e = ident_end(b, i + 1);
                let name = &s[i + 1..e];
                i = e;
                // Eski yozuv: `:before`, `:after` — psevdo-element.
                if matches!(name, "before" | "after") {
                    pseudo_element = Some(name.to_owned());
                    continue;
                }
                let mut arg = "";
                if b.get(i) == Some(&b'(') {
                    let close = find_unquoted(s, i + 1, b')')?;
                    arg = &s[i + 1..close];
                    i = close + 1;
                }
                let list = || -> Vec<Compound> {
                    split_top(arg, b',')
                        .into_iter()
                        .filter_map(|a| parse_selector(a.trim()))
                        .filter(|s| s.parts.len() == 1)
                        .map(|s| s.parts[0].0.clone())
                        .collect()
                };
                cur.pseudos.push(match name {
                    "hover" => Pseudo::Hover,
                    "active" => Pseudo::Active,
                    "focus" => Pseudo::Focus,
                    "focus-visible" => Pseudo::FocusVisible,
                    "focus-within" => Pseudo::FocusWithin,
                    "disabled" => Pseudo::Disabled,
                    "enabled" => Pseudo::Enabled,
                    "checked" => Pseudo::Checked,
                    "first-child" => Pseudo::FirstChild,
                    "last-child" => Pseudo::LastChild,
                    "root" => Pseudo::Root,
                    "empty" => Pseudo::Empty,
                    "not" => Pseudo::Not(list()),
                    "is" | "matches" | "-webkit-any" => Pseudo::Is(list()),
                    "where" => Pseudo::Where(list()),
                    "has" => {
                        let child = arg.trim_start().starts_with('>');
                        let inner = arg.trim_start().trim_start_matches('>');
                        let l: Vec<Compound> = split_top(inner, b',')
                            .into_iter()
                            .filter_map(|a| parse_selector(a.trim().trim_start_matches('>').trim()))
                            .filter(|s| s.parts.len() == 1)
                            .map(|s| s.parts[0].0.clone())
                            .collect();
                        Pseudo::Has(l, child)
                    }
                    "nth-child" | "nth-last-child" | "nth-of-type" | "nth-last-of-type" => {
                        match parse_nth(arg) {
                            Some((a, b)) => Pseudo::Nth {
                                a,
                                b,
                                of_type: name.ends_with("of-type"),
                                last: name.contains("last"),
                            },
                            None => Pseudo::Never,
                        }
                    }
                    "first-of-type" | "last-of-type" => Pseudo::Nth {
                        a: 0,
                        b: 1,
                        of_type: true,
                        last: name == "last-of-type",
                    },
                    "only-child" => Pseudo::Only(false),
                    "only-of-type" => Pseudo::Only(true),
                    "any-link" | "link" => Pseudo::AnyLink,
                    "placeholder-shown" => Pseudo::PlaceholderShown,
                    "required" => Pseudo::Required,
                    "optional" => Pseudo::Optional,
                    "read-only" => Pseudo::ReadOnly,
                    "read-write" => Pseudo::ReadWrite,
                    "valid" => Pseudo::Valid(true),
                    "invalid" => Pseudo::Valid(false),
                    "in-range" => Pseudo::InRange(true),
                    "out-of-range" => Pseudo::InRange(false),
                    "indeterminate" => Pseudo::Indeterminate,
                    "default" => Pseudo::Default,
                    "lang" => {
                        Pseudo::Lang(arg.trim().trim_matches(['"', '\'']).to_ascii_lowercase())
                    }
                    "dir" => Pseudo::Dir(arg.trim() == "rtl"),
                    "open" => Pseudo::Open,
                    "popover-open" => Pseudo::PopoverOpen,
                    "target" => Pseudo::Target,
                    // :visited va boshqalar — mos kelmaydi.
                    _ => Pseudo::Never,
                });
                has_cur = true;
            }
            _ if c.is_ascii_alphabetic() => {
                let e = ident_end(b, i);
                cur.tag = Some(s[i..e].to_ascii_lowercase());
                has_cur = true;
                i = e;
            }
            _ => return None,
        }
    }
    if has_cur || pseudo_element.is_some() {
        push(&mut parts, &mut cur, pending);
    }
    if parts.is_empty() {
        return None;
    }
    // Chapdan o'ngga yig'ildi; aloqalarni bir pog'ona siljitib, teskari qilamiz:
    // parts[i].1 — i-qism bilan undan chapdagi qism orasidagi aloqa.
    let combs: Vec<Comb> = parts.iter().map(|p| p.1).collect();
    let mut out: Vec<(Compound, Comb)> = Vec::with_capacity(parts.len());
    for (k, (compound, _)) in parts.into_iter().enumerate() {
        out.push((compound, combs[k]));
    }
    out.reverse();
    let specificity = out.iter().map(|(c, _)| spec(c)).sum();
    Some(Selector {
        parts: out,
        pseudo_element,
        specificity,
    })
}

fn spec(c: &Compound) -> u32 {
    let pseudo: u32 = c
        .pseudos
        .iter()
        .map(|p| match p {
            Pseudo::Not(l) | Pseudo::Is(l) | Pseudo::Has(l, _) => {
                l.iter().map(spec).max().unwrap_or(0)
            }
            Pseudo::Where(_) => 0,
            _ => 100,
        })
        .sum();
    u32::from(c.id.is_some()) * 10_000
        + (c.classes.len() + c.attrs.len()) as u32 * 100
        + pseudo
        + u32::from(c.tag.is_some())
}

fn parse_attr(s: &str) -> (String, AttrOp) {
    let unq = |v: &str| v.trim().trim_matches(|c| c == '"' || c == '\'').to_owned();
    for (op, mk) in [
        ("^=", AttrOp::Prefix as fn(String) -> AttrOp),
        ("$=", AttrOp::Suffix),
        ("*=", AttrOp::Contains),
        ("~=", AttrOp::Word),
        ("=", AttrOp::Eq),
    ] {
        if let Some((k, v)) = s.split_once(op) {
            return (k.trim().to_owned(), mk(unq(v)));
        }
    }
    (s.trim().to_owned(), AttrOp::Exists)
}

fn matches_selector(st: &State, id: NodeId, sel: &Selector) -> bool {
    match_from(st, id, &sel.parts, 0)
}

fn match_from(st: &State, id: NodeId, parts: &[(Compound, Comb)], k: usize) -> bool {
    if !match_compound(st, id, &parts[k].0) {
        return false;
    }
    if k + 1 == parts.len() {
        return true;
    }
    let dom = st.dom;
    match parts[k].1 {
        Comb::Child => dom
            .node(id)
            .parent
            .is_some_and(|p| match_from(st, p, parts, k + 1)),
        Comb::Descendant => {
            let mut cur = dom.node(id).parent;
            while let Some(p) = cur {
                if match_from(st, p, parts, k + 1) {
                    return true;
                }
                cur = dom.node(p).parent;
            }
            false
        }
        Comb::Next => prev_element(dom, id).is_some_and(|p| match_from(st, p, parts, k + 1)),
        Comb::Sibling => {
            let mut cur = prev_element(dom, id);
            while let Some(p) = cur {
                if match_from(st, p, parts, k + 1) {
                    return true;
                }
                cur = prev_element(dom, p);
            }
            false
        }
    }
}

/// Maydon qiymati (`value` xususiyati, bo'lmasa — atributi).
fn field_value(dom: &Dom, id: NodeId) -> String {
    if dom.tag(id) == "select" {
        let mut all = Vec::new();
        dom.walk(id, &mut all);
        let opts: Vec<NodeId> = all
            .into_iter()
            .filter(|n| dom.tag(*n) == "option")
            .collect();
        let chosen = opts
            .iter()
            .find(|o| dom.prop(**o, "selected") == Some("true"))
            .or_else(|| opts.iter().find(|o| dom.attr(**o, "selected").is_some()))
            .or(opts.first());
        return chosen
            .map(|o| {
                dom.attr(*o, "value")
                    .map_or_else(|| dom.text_content(*o), str::to_owned)
            })
            .unwrap_or_default();
    }
    dom.prop(id, "value")
        .or_else(|| dom.attr(id, "value"))
        .unwrap_or("")
        .to_owned()
}

/// Shu nomli radio guruhida biror tugma belgilanganmi.
fn radio_group_checked(st: &State, id: NodeId) -> bool {
    let dom = st.dom;
    let checked = |n: NodeId| {
        dom.prop(n, "checked") == Some("true")
            || (dom.prop(n, "checked").is_none() && dom.attr(n, "checked").is_some())
    };
    let Some(name) = dom.attr(id, "name") else {
        return checked(id);
    };
    let mut all = Vec::new();
    dom.walk(st.root, &mut all);
    all.into_iter().any(|n| {
        dom.tag(n) == "input"
            && dom.attr(n, "type") == Some("radio")
            && dom.attr(n, "name") == Some(name)
            && checked(n)
    })
}

/// Son yoki sana (`yyyy-mm-dd` → kunlar tartibi uchun son).
fn field_num(v: &str) -> Option<f64> {
    let v = v.trim();
    if let Ok(n) = v.parse::<f64>() {
        return n.is_finite().then_some(n);
    }
    let p: Vec<&str> = v.split(['-', 'T', ':']).collect();
    if p.len() >= 3 && p[0].len() == 4 {
        let mut n = 0.0;
        for x in &p {
            n = n * 100.0 + x.parse::<f64>().ok()?;
        }
        return Some(n * 100f64.powi(5 - p.len() as i32));
    }
    None
}

/// `:in-range`/`:out-of-range`: `min`/`max` bor son/sana maydonlari (bo'sh — oraliqda).
fn in_range(dom: &Dom, id: NodeId) -> Option<bool> {
    if dom.tag(id) != "input"
        || !matches!(
            dom.attr(id, "type"),
            Some("number" | "range" | "date" | "time" | "datetime-local" | "month" | "week")
        )
    {
        return None;
    }
    let (min, max) = (dom.attr(id, "min"), dom.attr(id, "max"));
    if min.is_none() && max.is_none() {
        return None;
    }
    let Some(v) = field_num(&field_value(dom, id)) else {
        return Some(true);
    };
    Some(
        min.and_then(field_num).is_none_or(|m| v >= m)
            && max.and_then(field_num).is_none_or(|m| v <= m),
    )
}

/// Cheklov tekshiruvi: `Some(true)` — to'g'ri, `Some(false)` — xato,
/// `None` — tekshirilmaydi (tugma, yashirin, o'chirilgan maydon).
fn validity(st: &State, id: NodeId) -> Option<bool> {
    let dom = st.dom;
    let tag = dom.tag(id);
    if matches!(tag, "form" | "fieldset") {
        let mut all = Vec::new();
        dom.walk(id, &mut all);
        return Some(
            all.into_iter()
                .filter(|n| *n != id && !matches!(dom.tag(*n), "form" | "fieldset"))
                .all(|n| validity(st, n) != Some(false)),
        );
    }
    let ty = dom.attr(id, "type").unwrap_or("text");
    let candidate = match tag {
        "select" | "textarea" => true,
        "input" => !matches!(ty, "button" | "submit" | "reset" | "hidden" | "image"),
        _ => false,
    };
    if !candidate || dom.flag(id, "disabled") || dom.flag(id, "readonly") {
        return None;
    }
    let required = dom.flag(id, "required");
    if ty == "checkbox" {
        return Some(
            !required
                || dom
                    .prop(id, "checked")
                    .map_or(dom.attr(id, "checked").is_some(), |c| c == "true"),
        );
    }
    if ty == "radio" {
        let group_required = required || {
            dom.attr(id, "name").is_some_and(|name| {
                let mut all = Vec::new();
                dom.walk(st.root, &mut all);
                all.into_iter().any(|n| {
                    dom.attr(n, "type") == Some("radio")
                        && dom.attr(n, "name") == Some(name)
                        && dom.flag(n, "required")
                })
            })
        };
        return Some(!group_required || radio_group_checked(st, id));
    }
    let v = field_value(dom, id);
    if v.is_empty() {
        return Some(!required);
    }
    let len = v.chars().count();
    let attr_n = |n: &str| dom.attr(id, n).and_then(|x| x.trim().parse::<usize>().ok());
    if attr_n("minlength").is_some_and(|m| len < m) || attr_n("maxlength").is_some_and(|m| len > m)
    {
        return Some(false);
    }
    let ok = match ty {
        "email" => v.split(',').all(|e| {
            let e = e.trim();
            e.split_once('@').is_some_and(|(a, d)| {
                !a.is_empty()
                    && !d.is_empty()
                    && !d.starts_with('.')
                    && !d.ends_with('.')
                    && !e.contains(char::is_whitespace)
                    && !d.contains('@')
            })
        }),
        "url" => v.split_once(':').is_some_and(|(scheme, rest)| {
            !scheme.is_empty()
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
                && !rest.is_empty()
        }),
        "number" | "range" | "date" | "time" | "datetime-local" | "month" | "week" => {
            field_num(&v).is_some() && in_range(dom, id) != Some(false)
        }
        _ => true,
    };
    Some(ok)
}

/// `:read-write`: tahrirlanadigan matn maydoni yoki `contenteditable`.
fn editable(dom: &Dom, id: NodeId) -> bool {
    let field = match dom.tag(id) {
        "textarea" => true,
        "input" => !matches!(
            dom.attr(id, "type").unwrap_or("text"),
            "checkbox"
                | "radio"
                | "range"
                | "button"
                | "submit"
                | "reset"
                | "file"
                | "color"
                | "image"
                | "hidden"
        ),
        _ => false,
    };
    (field && !dom.flag(id, "readonly") && !dom.flag(id, "disabled"))
        || dom
            .attr(id, "contenteditable")
            .is_some_and(|v| v != "false")
}

fn siblings(dom: &Dom, id: NodeId) -> Vec<NodeId> {
    dom.node(id)
        .parent
        .map(|p| {
            dom.node(p)
                .children
                .iter()
                .copied()
                .filter(|c| dom.is_element(*c))
                .collect()
        })
        .unwrap_or_default()
}

fn prev_element(dom: &Dom, id: NodeId) -> Option<NodeId> {
    let sib = siblings(dom, id);
    let pos = sib.iter().position(|s| *s == id)?;
    pos.checked_sub(1).map(|p| sib[p])
}

fn match_compound(st: &State, id: NodeId, c: &Compound) -> bool {
    let dom = st.dom;
    if !dom.is_element(id) {
        return false;
    }
    if let Some(t) = &c.tag
        && dom.tag(id) != t
    {
        return false;
    }
    if let Some(want) = &c.id
        && dom.attr(id, "id") != Some(want.as_str())
    {
        return false;
    }
    if !c.classes.iter().all(|cl| dom.has_class(id, cl)) {
        return false;
    }
    for (name, op) in &c.attrs {
        let Some(v) = dom.attr(id, name) else {
            return false;
        };
        let ok = match op {
            AttrOp::Exists => true,
            AttrOp::Eq(x) => v == x,
            AttrOp::Prefix(x) => v.starts_with(x.as_str()),
            AttrOp::Suffix(x) => v.ends_with(x.as_str()),
            AttrOp::Contains(x) => v.contains(x.as_str()),
            AttrOp::Word(x) => v.split_ascii_whitespace().any(|w| w == x),
        };
        if !ok {
            return false;
        }
    }
    c.pseudos.iter().all(|p| match p {
        Pseudo::Hover => st.hover.contains(&id),
        Pseudo::Active => st.active.is_some_and(|a| dom.is_ancestor(id, a)),
        Pseudo::Focus => st.focus == Some(id),
        Pseudo::FocusVisible => st.focus_visible && st.focus == Some(id),
        Pseudo::FocusWithin => st.focus.is_some_and(|f| dom.is_ancestor(id, f)),
        Pseudo::Disabled => dom.flag(id, "disabled"),
        Pseudo::Enabled => !dom.flag(id, "disabled"),
        Pseudo::Checked => {
            dom.prop(id, "checked") == Some("true")
                || (dom.tag(id) == "option" && dom.prop(id, "selected") == Some("true"))
        }
        Pseudo::FirstChild => siblings(dom, id).first() == Some(&id),
        Pseudo::LastChild => siblings(dom, id).last() == Some(&id),
        Pseudo::Root => id == st.root,
        Pseudo::Empty => dom.node(id).children.is_empty(),
        Pseudo::Not(list) => !list.iter().any(|c| match_compound(st, id, c)),
        Pseudo::Is(list) | Pseudo::Where(list) => list.iter().any(|c| match_compound(st, id, c)),
        Pseudo::Has(list, child) => {
            let mut kids = Vec::new();
            if *child {
                kids.extend(dom.node(id).children.iter().copied());
            } else {
                dom.walk(id, &mut kids);
                kids.retain(|k| *k != id);
            }
            kids.into_iter()
                .filter(|k| dom.is_element(*k))
                .any(|k| list.iter().any(|c| match_compound(st, k, c)))
        }
        &Pseudo::Nth {
            a,
            b,
            of_type,
            last,
        } => {
            let tag = dom.tag(id);
            let mut sib = siblings(dom, id);
            if of_type {
                sib.retain(|s| dom.tag(*s) == tag);
            }
            if last {
                sib.reverse();
            }
            sib.iter()
                .position(|s| *s == id)
                .is_some_and(|p| nth_matches(a, b, p as i32 + 1))
        }
        &Pseudo::Only(of_type) => {
            let tag = dom.tag(id);
            siblings(dom, id)
                .iter()
                .filter(|s| !of_type || dom.tag(**s) == tag)
                .count()
                == 1
        }
        Pseudo::AnyLink => matches!(dom.tag(id), "a" | "area") && dom.attr(id, "href").is_some(),
        Pseudo::PlaceholderShown => {
            matches!(dom.tag(id), "input" | "textarea")
                && dom.attr(id, "placeholder").is_some()
                && dom.prop(id, "value").unwrap_or("").is_empty()
        }
        Pseudo::Required => dom.flag(id, "required"),
        Pseudo::Optional => {
            matches!(dom.tag(id), "input" | "select" | "textarea") && !dom.flag(id, "required")
        }
        Pseudo::ReadWrite => editable(dom, id),
        Pseudo::ReadOnly => !editable(dom, id),
        &Pseudo::Valid(want) => validity(st, id) == Some(want),
        &Pseudo::InRange(want) => in_range(dom, id) == Some(want),
        Pseudo::Indeterminate => match dom.tag(id) {
            "input" => match dom.attr(id, "type") {
                Some("checkbox") => dom.prop(id, "indeterminate") == Some("true"),
                Some("radio") => !radio_group_checked(st, id),
                _ => false,
            },
            "progress" => dom.attr(id, "value").is_none() && dom.prop(id, "value").is_none(),
            _ => false,
        },
        Pseudo::Default => match dom.tag(id) {
            "input" => {
                matches!(dom.attr(id, "type"), Some("checkbox" | "radio"))
                    && dom.attr(id, "checked").is_some()
            }
            "option" => dom.attr(id, "selected").is_some(),
            _ => false,
        },
        Pseudo::Lang(want) => {
            let mut cur = Some(id);
            let mut lang = None;
            while let Some(n) = cur {
                if let Some(l) = dom.attr(n, "lang") {
                    lang = Some(l.to_ascii_lowercase());
                    break;
                }
                cur = dom.node(n).parent;
            }
            lang.is_some_and(|l| want == "*" || l == *want || l.starts_with(&format!("{want}-")))
        }
        &Pseudo::Dir(rtl) => {
            let mut cur = Some(id);
            let mut is_rtl = false;
            while let Some(n) = cur {
                if let Some(d @ ("rtl" | "ltr")) = dom.attr(n, "dir") {
                    is_rtl = d == "rtl";
                    break;
                }
                cur = dom.node(n).parent;
            }
            is_rtl == rtl
        }
        Pseudo::Target => st.target == Some(id),
        Pseudo::Open => matches!(dom.tag(id), "details" | "dialog") && dom.flag(id, "open"),
        Pseudo::PopoverOpen => dom.attr(id, "popover").is_some() && dom.flag(id, "popover-open"),
        Pseudo::Never => false,
    })
}

/// `@font-face`: `font-family`, `src: url(fayl)` (birinchi TrueType/OpenType fayl),
/// `font-weight` (600+ yoki `bold` — qalin).
fn font_face(body: &str) {
    let decls = parse_decls(body);
    let get = |n: &str| {
        decls
            .iter()
            .rev()
            .find(|d| d.name == n)
            .map(|d| d.value.trim())
    };
    let (Some(family), Some(src)) = (get("font-family"), get("src")) else {
        return;
    };
    let bold = get("font-weight").is_some_and(|w| {
        w == "bold"
            || w.split_whitespace()
                .next()
                .and_then(|n| n.parse::<u16>().ok())
                .is_some_and(|n| n >= 600)
    });
    for part in split_top(src, b',') {
        let p = part.trim();
        let Some(url) = p
            .strip_prefix("url(")
            .and_then(|r| r.split_once(')'))
            .map(|r| r.0)
        else {
            continue;
        };
        let path = url.trim().trim_matches(['"', '\'']);
        let path = path.strip_prefix("file://").unwrap_or(path);
        let lower = path.to_ascii_lowercase();
        if [".ttf", ".otf", ".ttc"].iter().any(|e| lower.ends_with(e)) {
            crate::font::register_face(family, path, bold);
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dom::Kind;
    use std::collections::BTreeMap;

    fn el(dom: &mut Dom, tag: &str, class: &str, parent: Option<NodeId>) -> NodeId {
        let mut attrs = BTreeMap::new();
        if !class.is_empty() {
            attrs.insert("class".to_owned(), class.to_owned());
        }
        let id = dom.push(Kind::Element {
            tag: tag.into(),
            attrs,
            props: BTreeMap::new(),
            styles: BTreeMap::new(),
        });
        if let Some(p) = parent {
            dom.node_mut(id).parent = Some(p);
            dom.node_mut(p).children.push(id);
        }
        id
    }

    fn value(sheet: &Sheet, st: &State, id: NodeId, name: &str) -> Option<String> {
        sheet
            .matching(st, id, None)
            .into_iter()
            .rev()
            .find(|d| d.name == name)
            .map(|d| d.value)
    }

    #[test]
    fn cascade_specificity_order_and_combinators() {
        let mut dom = Dom::default();
        let root = el(&mut dom, "html", "", None);
        let card = el(&mut dom, "div", "card big", Some(root));
        let wrap = el(&mut dom, "nur-r", "", Some(card));
        let btn = el(&mut dom, "button", "btn", Some(wrap));
        let mut sheet = Sheet::default();
        sheet.add(
            "/* izoh */ .btn{color:red;padding:1px} button.btn{color:blue}
             .card .btn{padding:2px} .card>.btn{margin:9px} .card>nur-r>.btn{margin:3px}
             .btn:hover:not(:disabled){color:green} @media (prefers-color-scheme:dark){.btn{color:black}}
             .x,.card.big{gap:4px} @keyframes k{from{opacity:0}to{opacity:1}}
             [data-a=\"1\"] .btn{width:1px}",
            Media {
                dark: false,
                width: 800.0,
                height: 600.0,
                reduced_motion: false,
            },
        );
        let hover = [btn];
        let mut st = State {
            dom: &dom,
            hover: &[],
            active: None,
            focus: None,
            focus_visible: false,
            root,
            target: None,
            containers: None,
        };
        assert_eq!(value(&sheet, &st, btn, "color").as_deref(), Some("blue"));
        assert_eq!(value(&sheet, &st, btn, "padding").as_deref(), Some("2px"));
        assert_eq!(value(&sheet, &st, btn, "margin").as_deref(), Some("3px"));
        assert_eq!(value(&sheet, &st, card, "gap").as_deref(), Some("4px"));
        assert_eq!(value(&sheet, &st, btn, "width"), None);
        st.hover = &hover;
        assert_eq!(value(&sheet, &st, btn, "color").as_deref(), Some("green"));
    }

    #[test]
    fn structural_pseudos() {
        assert_eq!(parse_nth("odd"), Some((2, 1)));
        assert_eq!(parse_nth("even"), Some((2, 0)));
        assert_eq!(parse_nth("-n + 3"), Some((-1, 3)));
        assert_eq!(parse_nth("2n-1"), Some((2, -1)));
        assert_eq!(parse_nth("5"), Some((0, 5)));
        assert!(nth_matches(-1, 3, 3) && !nth_matches(-1, 3, 4));
        assert!(nth_matches(2, -1, 1) && nth_matches(2, -1, 3) && !nth_matches(2, -1, 2));

        let mut dom = Dom::default();
        let root = el(&mut dom, "html", "", None);
        let list = el(&mut dom, "ul", "", Some(root));
        let lis: Vec<NodeId> = (0..5).map(|_| el(&mut dom, "li", "", Some(list))).collect();
        let p = el(&mut dom, "p", "", Some(list));
        let card = el(&mut dom, "div", "card", Some(root));
        el(&mut dom, "b", "hot", Some(card));
        let mut sheet = Sheet::default();
        sheet.add(
            "li:nth-child(odd){color:red} li:nth-child(-n+2){gap:1px}
             li:nth-last-child(1){margin:1px} p:only-of-type{color:blue}
             li:first-of-type{width:1px} li:last-of-type{width:2px}
             .card:has(.hot){color:green} ul:has(> .hot){color:black}
             :where(.card){padding:1px} div{padding:2px}",
            Media {
                dark: false,
                width: 800.0,
                height: 600.0,
                reduced_motion: false,
            },
        );
        let st = State {
            dom: &dom,
            hover: &[],
            active: None,
            focus: None,
            focus_visible: false,
            root,
            target: None,
            containers: None,
        };
        let v = |id, n| value(&sheet, &st, id, n);
        assert_eq!(v(lis[0], "color").as_deref(), Some("red"));
        assert_eq!(v(lis[1], "color"), None);
        assert_eq!(v(lis[4], "color").as_deref(), Some("red"));
        assert_eq!(v(lis[1], "gap").as_deref(), Some("1px"));
        assert_eq!(v(lis[2], "gap"), None);
        assert_eq!(v(lis[4], "margin"), None, "oxirgi bola — p");
        assert_eq!(v(p, "color").as_deref(), Some("blue"));
        assert_eq!(v(lis[0], "width").as_deref(), Some("1px"));
        assert_eq!(v(lis[4], "width").as_deref(), Some("2px"));
        assert_eq!(v(card, "color").as_deref(), Some("green"));
        assert_eq!(v(list, "color"), None);
        assert_eq!(
            v(card, "padding").as_deref(),
            Some("2px"),
            ":where aniqligi 0"
        );
    }

    #[test]
    fn media_queries() {
        let m = Media {
            dark: true,
            width: 800.0,
            height: 600.0,
            reduced_motion: false,
        };
        for (q, want) in [
            ("(min-width: 600px)", true),
            ("screen and (max-width: 40em)", false),
            ("(max-width: 500px), (prefers-color-scheme: dark)", true),
            ("not (prefers-color-scheme: dark)", false),
            ("not print", true),
            ("print", false),
            ("(orientation: landscape)", true),
            ("(min-height: 700px)", false),
            ("(width >= 800px)", true),
            ("(600px <= width < 800px)", false),
            ("(400px < width <= 800px) and (height > 500px)", true),
            ("(min-aspect-ratio: 4/3)", true),
            ("(hover: hover) and (pointer: fine)", true),
            ("(prefers-reduced-motion)", false),
            ("only screen and (min-width: 768px)", true),
            ("(unknown-feature: 1)", false),
        ] {
            assert_eq!(media_matches(q, m), want, "{q}");
        }
    }

    #[test]
    fn supports_layers_and_nesting() {
        assert!(supports("(display: grid)"));
        assert!(!supports("(display-x: grid)"));
        assert!(supports("not (frobnicate: 1)"));
        assert!(supports("(gap: 1px) and (clip-path: circle())"));
        assert!(supports("(zzz: 1) or (color: red)"));
        assert!(supports("selector(:has(.a))"));
        assert!(supports("(--custom: 1)"));

        let mut dom = Dom::default();
        let root = el(&mut dom, "html", "", None);
        let card = el(&mut dom, "div", "card", Some(root));
        let title = el(&mut dom, "h2", "title", Some(card));
        let btn = el(&mut dom, "button", "btn primary", Some(card));
        let mut sheet = Sheet::default();
        sheet.add(
            "@layer base, theme;
             @layer theme { .btn { color: red; gap: 1px !important } }
             @layer base { #x, .btn.primary { color: blue; gap: 2px !important } }
             button { padding: 3px }
             @layer theme { button.btn.primary { padding: 9px } }
             @supports (display: grid) { .card { display: grid } }
             @supports (bogus: 1) { .card { color: pink } }
             .card {
               margin: 1px;
               & > .title { margin: 2px; &:hover { margin: 5px } }
               .btn { width: 3px }
               &.card { height: 4px }
               @media (min-width: 100px) { outline: 1px }
             }",
            Media {
                dark: false,
                width: 800.0,
                height: 600.0,
                reduced_motion: false,
            },
        );
        let st = State {
            dom: &dom,
            hover: &[],
            active: None,
            focus: None,
            focus_visible: false,
            root,
            target: None,
            containers: None,
        };
        let v = |id, n| value(&sheet, &st, id, n);
        assert_eq!(
            v(btn, "color").as_deref(),
            Some("red"),
            "keyingi qatlam kuchliroq"
        );
        assert_eq!(
            v(btn, "gap").as_deref(),
            Some("2px"),
            "!important — oldingi qatlam"
        );
        assert_eq!(
            v(btn, "padding").as_deref(),
            Some("3px"),
            "qatlamsiz — eng kuchli"
        );
        assert_eq!(v(card, "display").as_deref(), Some("grid"));
        assert_eq!(v(card, "color"), None);
        assert_eq!(v(card, "margin").as_deref(), Some("1px"));
        assert_eq!(v(title, "margin").as_deref(), Some("2px"));
        assert_eq!(v(btn, "width").as_deref(), Some("3px"));
        assert_eq!(v(card, "height").as_deref(), Some("4px"));
        assert_eq!(v(card, "outline").as_deref(), Some("1px"));
    }
}
