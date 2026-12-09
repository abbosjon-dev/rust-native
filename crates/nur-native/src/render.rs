//! # Sahna: DOM + CSS → quti daraxti → piksellar
//!
//! 1. [`build`] — har bir element uchun uslub hisoblanadi, matnlar paragraflarga
//!    yig'iladi, `display: contents` (`nur-r`) olib tashlanadi.
//! 2. [`crate::layout`] — o'lchamlar va joylar.
//! 3. [`Painter`] — chizish (CSS tartibida: fon → chegara → kontent → bolalar,
//!    joylashgan elementlar `z-index` bo'yicha keyin) va bosish maydonlari.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use nur::backend::NodeId;

use crate::css::{Sheet, State};
use crate::dom::Dom;
use crate::font::Fonts;
use crate::layout::{Control, Ctx, Kind, LBox, Rect, Run, kind_for};
use crate::raster::{Canvas, Clip, Color, Path, Point, pt, stroke};
use crate::style::{Cursor, Display, Env, Image, Position, Style, compute};
use crate::svg;

// ───────────────────────────── Qurish ─────────────────────────────

pub struct Builder<'a> {
    pub dom: &'a Dom,
    pub sheet: &'a Sheet,
    pub state: &'a State<'a>,
    pub env: Env,
    /// Animatsiyalar (yo'q bo'lsa — uslub o'zgarishsiz).
    pub anim: Option<&'a std::cell::RefCell<crate::anim::Animator>>,
    /// Fokusdagi matn maydonida kursor o'rni (`None` — oxirida).
    pub caret: Option<usize>,
    /// Belgilash boshlangan nuqta (fokusdagi matn maydonida).
    pub anchor: Option<usize>,
    /// Kursor miltillab, hozir ko'rinmaydi.
    pub blink_off: bool,
    /// CSS hisoblagichlari: (nom, qiymat, ko'lam — reset qilingan elementning ota-onasi).
    pub counters: std::cell::RefCell<Vec<(Rc<str>, i64, NodeId)>>,
}

enum Item {
    Box(LBox),
    Text(Run),
}

/// Anonim quti uslubi: faqat meros qilinadigan xossalar.
fn anonymous(parent: &Style) -> Style {
    Style {
        display: Display::Block,
        color: parent.color,
        font_size: parent.font_size,
        weight: parent.weight,
        line_height: parent.line_height,
        lh_factor: parent.lh_factor,
        letter_spacing: parent.letter_spacing,
        word_spacing: parent.word_spacing,
        indent: parent.indent,
        text_justify: parent.text_justify,
        text_align: parent.text_align,
        wrap_balance: parent.wrap_balance,
        wrap_pretty: parent.wrap_pretty,
        hyphens: parent.hyphens,
        break_all: parent.break_all,
        tab_size: parent.tab_size,
        align_last: parent.align_last,
        rtl: parent.rtl,
        nowrap: parent.nowrap,
        ws: parent.ws,
        ellipsis: parent.ellipsis,
        line_clamp: parent.line_clamp,
        deco: parent.deco,
        deco_thick: parent.deco_thick,
        deco_offset: parent.deco_offset,
        small_caps: parent.small_caps,
        quotes: parent.quotes.clone(),
        list_image: parent.list_image.clone(),
        pixelated: parent.pixelated,
        hang_first: parent.hang_first,
        interp_size: parent.interp_size,
        tabular_nums: parent.tabular_nums,
        no_kern: parent.no_kern,
        underline_under: parent.underline_under,
        text_trim: parent.text_trim,
        zoom: parent.zoom,
        emphasis: parent.emphasis.clone(),
        text_stroke: parent.text_stroke,
        list_inside: parent.list_inside,
        bar_colors: parent.bar_colors,
        thin_scrollbar: parent.thin_scrollbar,
        deco_style: parent.deco_style,
        deco_color: parent.deco_color,
        upper: parent.upper,
        italic: parent.italic,
        text_shadow: parent.text_shadow,
        no_select: parent.no_select,
        visible: parent.visible,
        pointer_events: parent.pointer_events,
        vars: parent.vars.clone(),
        cursor: parent.cursor,
        text_fill: parent.text_fill,
        ..Style::initial()
    }
}

impl Builder<'_> {
    /// `cq*` birliklari uchun: eng yaqin ota konteynerning o'lchami.
    fn env_at(&self, id: NodeId) -> Env {
        let Some(map) = self.state.containers.filter(|m| !m.is_empty()) else {
            return self.env;
        };
        let mut cur = self.dom.node(id).parent;
        while let Some(a) = cur {
            if let Some((_, w, h)) = map.get(&a) {
                return Env {
                    cq: (*w, *h),
                    ..self.env
                };
            }
            cur = self.dom.node(a).parent;
        }
        self.env
    }

    pub fn style_of(&self, id: NodeId, parent: &Style) -> Style {
        let dom = self.dom;
        let mut decls = self.sheet.matching(self.state, id, None);
        // `[popover]`: UA uslubi — oyna o'rtasida, chegarali oq quti; yopiq bo'lsa yashirin.
        if dom.attr(id, "popover").is_some() {
            let open = dom.flag(id, "popover-open");
            let ua = [
                ("position", "fixed"),
                ("inset", "0"),
                ("margin", "auto"),
                ("width", "fit-content"),
                ("height", "fit-content"),
                ("border", "1px solid black"),
                ("padding", "0.25em"),
                ("background", "white"),
                ("color", "black"),
                ("overflow", "auto"),
                ("display", if open { "block" } else { "none" }),
            ];
            let ua = ua.into_iter().map(|(k, v)| crate::css::Decl {
                name: k.into(),
                value: v.into(),
                important: false,
            });
            decls.splice(0..0, ua);
            if !open {
                // Yopiq popover — muallif `display` i ham uni ko'rsatmaydi.
                decls.retain(|d| d.name != "display");
                decls.push(crate::css::Decl {
                    name: "display".into(),
                    value: "none".into(),
                    important: false,
                });
            }
        }
        let inline: Vec<(String, String)> = dom
            .inline_styles(id)
            .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default();
        // `dir` atributi (CSS `direction` bermagan bo'lsa) — hisoblashdan oldin,
        // chunki mantiqiy xossalar yo'nalishga bog'liq.
        let dir = match dom.attr(id, "dir") {
            Some(d @ ("rtl" | "ltr"))
                if !decls.iter().any(|d| d.name == "direction")
                    && !inline.iter().any(|(k, _)| k == "direction") =>
            {
                Some(d == "rtl")
            }
            _ => None,
        };
        let flipped;
        let parent = match dir {
            Some(rtl) if rtl != parent.rtl => {
                flipped = Style {
                    rtl,
                    ..parent.clone()
                };
                &flipped
            }
            _ => parent,
        };
        let mut s = compute(dom.tag(id), &decls, &inline, parent, self.env_at(id));
        // UA qoidasi: `[hidden] { display: none }` (agar CSS boshqacha demasa).
        if dom.flag(id, "hidden") && !decls.iter().any(|d| d.name == "display") {
            s.display = Display::None;
        }
        if let Some(rtl) = dir {
            s.rtl = rtl;
        }
        // `content-visibility: hidden` + `contain-intrinsic-size`: o'lcham o'rinbosari.
        if s.content_hidden
            && let Some((iw, ih)) = s.intrinsic
        {
            if s.height == crate::style::Len::Auto {
                s.height = ih;
            }
            if s.width == crate::style::Len::Auto && s.width_fit != 0 {
                s.width = iw;
            }
        }
        // UA: `a:any-link { color: -webkit-link; text-decoration: underline; cursor: pointer }`.
        if dom.tag(id) == "a" && dom.attr(id, "href").is_some() {
            let set = |name: &str| {
                decls
                    .iter()
                    .any(|d| d.name == name || d.name.starts_with(&format!("{name}-")))
                    || inline
                        .iter()
                        .any(|(k, _)| k == name || k.starts_with(&format!("{name}-")))
            };
            if !set("color") {
                s.color = crate::raster::Color::rgb(0, 0, 238);
            }
            if !set("text-decoration") {
                s.deco |= crate::style::UNDERLINE;
            }
            if s.cursor == crate::style::Cursor::Auto {
                s.cursor = crate::style::Cursor::Pointer;
            }
        }
        // `<ol type="a|A|i|I|1">` (CSS `list-style` bermagan bo'lsa).
        if dom.tag(id) == "ol"
            && let Some(t) = dom.attr(id, "type")
            && !decls.iter().any(|d| d.name.starts_with("list-style"))
        {
            s.list_style = match t {
                "a" => 6,
                "A" => 7,
                "i" => 8,
                "I" => 9,
                _ => 4,
            };
        }
        // `<dialog>`: `open` bo'lmasa ko'rinmaydi.
        if dom.tag(id) == "dialog"
            && !dom.flag(id, "open")
            && !decls.iter().any(|d| d.name == "display")
        {
            s.display = Display::None;
        }
        // `abbr[title]`: nuqtali tagchiziq.
        if dom.tag(id) == "abbr"
            && dom.attr(id, "title").is_some()
            && !decls.iter().any(|d| d.name.starts_with("text-decoration"))
        {
            s.deco |= crate::style::UNDERLINE;
            s.deco_style = 2;
        }
        // `<td colspan>`: span grid_col.2 da saqlanadi.
        if s.table == 4
            && let Some(n) = dom.attr(id, "colspan").and_then(|v| v.parse::<u16>().ok())
        {
            s.grid_col.2 = n.clamp(1, 1000);
        }
        // `<td rowspan>`: grid_row.2 da (0 — "guruh oxirigacha" kabi, bu yerda 1).
        if s.table == 4
            && let Some(n) = dom.attr(id, "rowspan").and_then(|v| v.parse::<u16>().ok())
        {
            s.grid_row.2 = n.clamp(1, 65534);
        }
        s
    }

    /// Hujjat ildizidan (html) quti daraxti.
    pub fn build_root(&self, root: NodeId) -> LBox {
        let mut base = Style::initial();
        base.font_size = self.env.root_font;
        let style = Rc::new({
            let mut s = self.style_of(root, &base);
            s.display = Display::Block;
            s
        });
        let mut b = LBox::new(Some(root), style.clone(), Kind::Block);
        b.children = self.children(root, &style, false);
        b
    }

    fn element(&self, id: NodeId, parent: &Rc<Style>) -> Vec<Item> {
        let mut style = self.style_of(id, parent);
        let exiting = self
            .anim
            .is_some_and(|a| a.borrow_mut().discrete_display(id, &mut style));
        if let Some(anim) = self.anim
            && style.display != Display::None
        {
            // `@starting-style`: birinchi paydo bo'lganda o'tish shu uslubdan boshlanadi.
            let start = (self.sheet.has_starting()
                && !style.transitions.is_empty()
                && anim.borrow().is_new(id))
            .then(|| self.sheet.starting(self.state, id))
            .flatten()
            .map(|decls| {
                let inline: Vec<(String, String)> = self
                    .dom
                    .inline_styles(id)
                    .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                    .unwrap_or_default();
                compute(self.dom.tag(id), &decls, &inline, parent, self.env_at(id))
            });
            // `animation-timeline: scroll() / view()` — aylantirish ulushi.
            let tl = style
                .animation
                .iter()
                .chain(style.more_anims.iter().flat_map(|m| m.iter()))
                .map(|a| (a.timeline, a.range))
                .find(|t| t.0 != 0);
            let p = tl.and_then(|(kind, range)| {
                let mut chain = vec![id];
                let mut cur = self.dom.node(id).parent;
                while let Some(a) = cur {
                    chain.push(a);
                    cur = self.dom.node(a).parent;
                }
                anim.borrow().timeline_progress(kind, range, &chain)
            });
            anim.borrow_mut().timeline_p = p;
            anim.borrow_mut().apply_from(
                id,
                &mut style,
                &self.sheet.keyframes,
                self.env_at(id),
                start.as_ref(),
            );
            if exiting && anim.borrow_mut().exit_done(id) {
                style.display = Display::None;
            }
        }
        if style.display != Display::None
            && let Some(ops) = &style.counters
        {
            let scope = self.dom.node(id).parent.unwrap_or(id);
            self.counter_ops(ops, scope);
        }
        match style.display {
            Display::None => Vec::new(),
            Display::Contents => {
                let style = Rc::new(style);
                self.items(id, &style)
            }
            _ if self.dom.tag(id) == "ruby" && style.display == Display::Inline => {
                vec![Item::Box(self.ruby_box(id, Rc::new(style)))]
            }
            _ => {
                let style = Rc::new(style);
                let mut out = Vec::new();
                // `::backdrop`: ochiq popover orqasida butun oynani qoplovchi quti.
                if self.sheet.has_pseudo("backdrop")
                    && self.dom.attr(id, "popover").is_some()
                    && self.dom.flag(id, "popover-open")
                {
                    let mut decls = self.sheet.matching(self.state, id, Some("backdrop"));
                    if !decls.is_empty() {
                        let ua = [("position", "fixed"), ("inset", "0"), ("display", "block")];
                        decls.splice(
                            0..0,
                            ua.into_iter().map(|(k, v)| crate::css::Decl {
                                name: k.into(),
                                value: v.into(),
                                important: false,
                            }),
                        );
                        let bs = compute("div", &decls, &[], &style, self.env);
                        out.push(Item::Box(LBox::new(None, Rc::new(bs), Kind::Block)));
                    }
                }
                out.push(Item::Box(self.element_box(id, style)));
                out
            }
        }
    }

    /// `<ruby>asos<rt>izoh</rt></ruby>`: izoh kichik shriftda asos ustida,
    /// ikkalasi markazda; quti matn ichida atom (tayanch — asos qatori).
    fn ruby_box(&self, id: NodeId, style: Rc<Style>) -> LBox {
        let dom = self.dom;
        let (mut base, mut ann) = (String::new(), String::new());
        let mut rt_style: Option<Style> = None;
        for &c in &dom.node(id).children {
            if dom.is_element(c) {
                match dom.tag(c) {
                    "rt" => {
                        ann.push_str(dom.text_content(c).trim());
                        if rt_style.is_none() {
                            rt_style = Some(self.style_of(c, &style));
                        }
                    }
                    "rp" => {}
                    _ => base.push_str(&dom.text_content(c)),
                }
            } else if let Some(t) = dom.text(c) {
                base.push_str(t);
            }
        }
        let mut rs = rt_style.unwrap_or_else(|| (*style).clone());
        if (rs.font_size - style.font_size).abs() < 0.01 {
            rs.font_size = style.font_size * 0.5;
        }
        rs.line_height = rs.font_size * 1.2;
        rs.lh_factor = None;
        rs.display = Display::Inline;
        let mut bs = (*style).clone();
        bs.display = Display::Block;
        bs.inline_block = true;
        bs.width_fit = 1;
        bs.text_align = crate::style::Align::Center;
        bs.ruby = true;
        let bs = Rc::new(bs);
        let para = |text: String, st: Rc<Style>| {
            let mut a = anonymous(&bs);
            a.font_size = st.font_size;
            a.line_height = st.line_height;
            a.lh_factor = None;
            LBox::new(
                None,
                Rc::new(a),
                Kind::Para {
                    runs: vec![Run::new(text, st)],
                    lines: Vec::new(),
                },
            )
        };
        let mut b = LBox::new(Some(id), bs.clone(), Kind::Block);
        if !ann.is_empty() {
            b.children.push(para(ann, Rc::new(rs)));
        }
        b.children.push(para(base.trim().to_owned(), style));
        b
    }

    fn element_box(&self, id: NodeId, style: Rc<Style>) -> LBox {
        let dom = self.dom;
        let tag = dom.tag(id);
        let control = match tag {
            "input" => {
                let ty = dom.attr(id, "type").unwrap_or("text");
                Some(match ty {
                    "range" => self.range_control(id, &style),
                    "checkbox" | "radio" if !style.appearance_none => Control::Check {
                        radio: ty == "radio",
                        checked: dom.prop(id, "checked") == Some("true"),
                    },
                    "checkbox" | "radio" | "file" | "color" => Control::Plain,
                    _ => self.text_control(id, &style),
                })
            }
            "textarea" => Some(self.text_control(id, &style)),
            "progress" | "meter" if !style.appearance_none => Some(meter_control(dom, id)),
            "img" => Some(Control::Img(dom.attr(id, "src").and_then(crate::img::load))),
            "select" => {
                let options: Vec<NodeId> = {
                    let mut all = Vec::new();
                    dom.walk(id, &mut all);
                    all.into_iter()
                        .filter(|n| dom.tag(*n) == "option")
                        .collect()
                };
                let chosen = options
                    .iter()
                    .find(|o| dom.prop(**o, "selected") == Some("true"))
                    .or(options.first());
                Some(Control::Select(
                    chosen.map(|o| dom.text_content(*o)).unwrap_or_default(),
                ))
            }
            _ => None,
        };
        if let Some(c) = control {
            let style = if matches!(c, Control::Meter { .. }) {
                // Brauzer: `progress` 10em × 1em, `meter` 5em × 1em, inline-block.
                let mut s = (*style).clone();
                let em = s.font_size;
                if s.width.is_auto() {
                    s.width = crate::style::Len::px(if tag == "meter" { 5.0 } else { 10.0 } * em);
                }
                if s.height.is_auto() {
                    s.height = crate::style::Len::px(em);
                }
                Rc::new(s)
            } else if matches!(c, Control::Check { .. }) {
                // Brauzerdagi 13×13 quti: `input` UA uslubidagi padding/ramka/fon yo'q.
                let mut s = (*style).clone();
                s.padding = [crate::style::Len::ZERO; 4];
                s.border = [0.0; 4];
                s.bg = Color::TRANSPARENT;
                for d in [&mut s.width, &mut s.height] {
                    if d.is_auto() {
                        *d = crate::style::Len::px(13.0);
                    }
                }
                if s.margin.iter().all(|m| *m == crate::style::Len::ZERO) {
                    s.margin = [3.0, 3.0, 3.0, 4.0].map(crate::style::Len::px);
                }
                Rc::new(s)
            } else {
                style
            };
            return LBox::new(Some(id), style, Kind::Control(c));
        }
        let is_flex = style.display == Display::Flex;
        let mut b = LBox::new(Some(id), style.clone(), kind_for(&style));
        if tag == "li" && style.display == Display::Block {
            b.marker = self.list_marker(id, &style);
            if style.list_image.is_some() && b.marker.is_none() {
                b.marker = Some(String::new());
            }
            // `li::marker`: rang, shrift, `content` (o'z matni).
            if self.sheet.has_pseudo("marker") {
                let decls = self.sheet.matching(self.state, id, Some("marker"));
                if !decls.is_empty() {
                    if let Some(c) = decls.iter().rev().find(|d| d.name == "content") {
                        let c = c.value.trim();
                        b.marker = match c {
                            "normal" => b.marker.take(),
                            "none" => None,
                            _ => Some(
                                content_text(self.dom, id, c, &self.counters.borrow())
                                    .replace('\u{E000}', "“")
                                    .replace('\u{E001}', "”"),
                            ),
                        };
                    }
                    b.marker_style = Some(Rc::new(compute("span", &decls, &[], &style, self.env)));
                }
            }
        }
        // `list-style-position: inside`: marker — birinchi qatordagi oddiy matn.
        let prefix = if style.list_inside {
            b.marker.take().map(|m| {
                let ms = b.marker_style.take().unwrap_or_else(|| style.clone());
                let gap = if m.ends_with(char::is_whitespace) {
                    ""
                } else {
                    " "
                };
                Run::new(format!("{m}{gap}"), ms)
            })
        } else {
            None
        };
        b.children = self.children_with(id, &style, is_flex, prefix);
        if !is_flex && style.display != Display::Inline && self.sheet.has_pseudo("first-line") {
            self.first_line(id, &style, &mut b.children);
        }
        // `order`: flex/grid bolalari shu tartibda joylanadi va chiziladi.
        if is_flex && b.children.iter().any(|c| c.style.order != 0) {
            b.children.sort_by_key(|c| c.style.order);
        }
        b
    }

    /// `<li>` markeri: tur — `list-style-type`, raqam — oldingi `li`lar soni (`<ol start>`).
    fn list_marker(&self, id: NodeId, style: &Style) -> Option<String> {
        Some(match style.list_style {
            1 => "•".into(),
            2 => "◦".into(),
            3 => "▪".into(),
            4..=10 | 100.. => {
                let dom = self.dom;
                let parent = dom.node(id).parent?;
                let items: Vec<NodeId> = dom
                    .node(parent)
                    .children
                    .iter()
                    .copied()
                    .filter(|c| dom.is_element(*c) && dom.tag(*c) == "li")
                    .collect();
                let before = items.iter().take_while(|c| **c != id).count() as i64;
                // `<ol reversed>`: kamayib boradi (standart boshi — elementlar soni).
                let reversed = dom.attr(parent, "reversed").is_some();
                let start: i64 = dom
                    .attr(parent, "start")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(if reversed { items.len() as i64 } else { 1 });
                let n = dom
                    .attr(id, "value")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(if reversed {
                        start - before
                    } else {
                        start + before
                    });
                match crate::style::counter_style(style.list_style) {
                    Some(cs) => {
                        let t = crate::style::custom_counter_text(n, &cs);
                        format!("{}{t}{}", cs.prefix, cs.suffix.trim_end())
                    }
                    None => format!("{}.", counter_text(n, style.list_style)),
                }
            }
            _ => return None,
        })
    }

    fn range_control(&self, id: NodeId, style: &Style) -> Control {
        let (min, max, _, value) = range_values(self.dom, id);
        let part = |name: &str, default: &dyn Fn(&mut Style)| {
            let decls = self.sheet.matching(self.state, id, Some(name));
            let mut s = compute("div", &decls, &[], style, self.env);
            if decls.is_empty() {
                default(&mut s);
            }
            Rc::new(s)
        };
        // Mavzu bo'lmasa — oddiy ko'rinish.
        let track = part("-webkit-slider-runnable-track", &|s| {
            s.height = crate::style::Len::px(4.0);
            s.radius = [2.0; 4];
            s.gradient = Some(Rc::new(crate::style::Gradient {
                kind: crate::style::GradKind::Linear {
                    angle: 90.0,
                    corner: None,
                },
                stops: vec![
                    (style.accent_color(), None),
                    (Color::rgb(200, 200, 200), None),
                ],
                repeat: false,
            }));
        });
        let thumb = part("-webkit-slider-thumb", &|s| {
            s.width = crate::style::Len::px(16.0);
            s.height = crate::style::Len::px(16.0);
            s.radius = [8.0; 4];
            s.bg = style.accent_color();
        });
        let fill = if max > min {
            ((value - min) / (max - min)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        Control::Range { fill, track, thumb }
    }

    /// `::selection` foni (bo'lmasa — brauzerdagidek ko'k).
    pub fn selection_bg(&self, id: NodeId, style: &Style) -> Color {
        self.sheet
            .matching(self.state, id, Some("selection"))
            .iter()
            .rev()
            .find(|d| d.name == "background-color" || d.name == "background")
            .and_then(|d| {
                crate::style::parse_color(
                    &crate::style::substitute(&d.value, &style.vars),
                    style.color,
                )
            })
            .unwrap_or(Color::rgba(51, 144, 255, 0.35))
    }

    fn text_control(&self, id: NodeId, style: &Style) -> Control {
        let dom = self.dom;
        let value = dom
            .prop(id, "value")
            .or_else(|| dom.attr(id, "value"))
            .unwrap_or("")
            .to_owned();
        let ph = self.sheet.matching(self.state, id, Some("placeholder"));
        let placeholder_color = ph
            .iter()
            .rev()
            .find(|d| d.name == "color")
            .and_then(|d| {
                crate::style::parse_color(
                    &crate::style::substitute(&d.value, &style.vars),
                    style.color,
                )
            })
            .unwrap_or(style.color.with_alpha(0.5));
        let n = value.chars().count();
        let caret = (self.state.focus == Some(id)).then(|| self.caret.unwrap_or(n).min(n));
        let selection = caret.and_then(|c| {
            let a = self.anchor?.min(n);
            if a == c {
                return None;
            }
            Some((a.min(c), a.max(c), self.selection_bg(id, style)))
        });
        Control::Text {
            value,
            placeholder: match dom.attr(id, "placeholder") {
                Some(p) => p.to_owned(),
                // Sana maydoni: qiymat ko'rinishi (yil-oy-kun).
                None if dom.attr(id, "type") == Some("date") => "yyyy-oo-kk".to_owned(),
                None => String::new(),
            },
            placeholder_color,
            caret,
            selection,
            blink_off: self.blink_off,
            rows: if dom.tag(id) == "textarea" {
                dom.attr(id, "rows")
                    .and_then(|r| r.parse().ok())
                    .unwrap_or(2u32)
                    .max(1)
            } else {
                0
            },
        }
    }

    /// Bolalarning "elementlari": qutilar va matn bo'laklari (contents ochilgan).
    /// `::before` / `::after`: `content` bo'lsa — qo'shimcha quti yoki matn.
    fn pseudo(&self, id: NodeId, which: &str, parent: &Rc<Style>) -> Option<Item> {
        let decls = self.sheet.matching(self.state, id, Some(which));
        // `<q>`: UA `q::before { content: open-quote }`, `q::after { content: close-quote }`.
        let ua_quote = match which {
            "before" => "open-quote",
            _ => "close-quote",
        };
        let content = match decls.iter().rev().find(|d| d.name == "content") {
            Some(d) => d.value.trim(),
            None if self.dom.tag(id) == "q" => ua_quote,
            None => return None,
        };
        if matches!(content, "none" | "normal") {
            return None;
        }
        let mut style = compute("span", &decls, &[], parent, self.env);
        if style.display == Display::None {
            return None;
        }
        if let Some(ops) = &style.counters {
            self.counter_ops(ops, id);
        }
        // Ichma-ich `<q>` darajasi: tashqisi “…”, ichkisi ‘…’ (yoki `quotes` juftlari).
        let depth = {
            let mut d = 0;
            let mut cur = self.dom.node(id).parent;
            while let Some(a) = cur {
                if self.dom.is_element(a) && self.dom.tag(a) == "q" {
                    d += 1;
                }
                cur = self.dom.node(a).parent;
            }
            d
        };
        let pair = match &style.quotes {
            Some(q) if !q.is_empty() => q[depth.min(q.len() - 1)].clone(),
            _ if depth % 2 == 1 => ("‘".to_owned(), "’".to_owned()),
            _ => ("“".to_owned(), "”".to_owned()),
        };
        let text = content_text(self.dom, id, content, &self.counters.borrow())
            .replace('\u{E000}', &pair.0)
            .replace('\u{E001}', &pair.1);
        if let Some(anim) = self.anim {
            // Psevdo-elementning DOM tuguni yo'q — animatsiya uchun barqaror kalit.
            let key = NodeId(0x8000_0000 | (id.0 << 1) | u32::from(which == "after"));
            anim.borrow_mut()
                .apply(key, &mut style, &self.sheet.keyframes, self.env);
        }
        let style = Rc::new(style);
        if style.display == Display::Inline {
            return (!text.is_empty()).then_some(Item::Text(Run::new(text, style)));
        }
        let mut b = LBox::new(None, style.clone(), kind_for(&style));
        if !text.is_empty() {
            b.children.push(LBox::new(
                None,
                Rc::new(anonymous(&style)),
                Kind::Para {
                    runs: vec![Run::new(text, style.clone())],
                    lines: Vec::new(),
                },
            ));
        }
        Some(Item::Box(b))
    }

    fn items(&self, id: NodeId, style: &Rc<Style>) -> Vec<Item> {
        let dom = self.dom;
        let mut out: Vec<Item> = Vec::new();
        if style.content_hidden {
            return out;
        }
        // `<summary>`: ochish uchburchagi (`list-style: none` bo'lmasa).
        if dom.tag(id) == "summary"
            && style.list_style != 0
            && let Some(p) = dom.node(id).parent
            && dom.tag(p) == "details"
            && dom.summary_of(p) == Some(id)
        {
            let mark = if dom.flag(p, "open") { "▾ " } else { "▸ " };
            out.push(Item::Text(Run::new(mark.into(), style.clone())));
        }
        out.extend(self.pseudo(id, "before", style));
        // Yopiq `<details>`: faqat birinchi `<summary>` ko'rinadi.
        let shown = (dom.tag(id) == "details" && !dom.flag(id, "open")).then(|| dom.summary_of(id));
        for &c in &self.dom.node(id).children {
            if shown.is_some_and(|s| s != Some(c)) {
                continue;
            }
            if self.dom.is_element(c) && self.dom.tag(c) == "wbr" {
                // Uzilish imkoniyati (nol enli).
                out.push(Item::Text(Run::new("\u{200b}".into(), style.clone())));
                continue;
            }
            if self.dom.is_element(c) && self.dom.tag(c) == "br" {
                // Qattiq uzilish: `pre-line` uslubli "\n".
                let mut st = anonymous(style);
                st.ws = st.ws.max(1);
                out.push(Item::Text(Run::new("\n".into(), Rc::new(st))));
                continue;
            }
            if let Some(t) = self.dom.text(c) {
                let text = match style.upper {
                    1 => t.to_uppercase(),
                    2 => t.to_lowercase(),
                    3 => capitalize(t),
                    _ => t.to_owned(),
                };
                if style.small_caps != 0 {
                    small_caps(&text, style, &mut out);
                } else {
                    out.push(Item::Text(Run::new(text, style.clone())));
                }
            } else {
                out.extend(self.element(c, style));
            }
        }
        out.extend(self.pseudo(id, "after", style));
        if style.display != Display::Inline && self.sheet.has_pseudo("first-letter") {
            self.first_letter(id, &mut out);
        }
        // Shu element ichida ochilgan hisoblagichlar ko'lami tugadi.
        self.counters.borrow_mut().retain(|c| c.2 != id);
        out
    }

    /// `::first-letter`: birinchi matn bo'lagining birinchi harfi (oldidagi va
    /// ortidagi tinish belgilari bilan) alohida uslubda.
    fn first_letter(&self, id: NodeId, out: &mut Vec<Item>) {
        let Some(i) = out.iter().position(|it| match it {
            Item::Text(r) => !r.text.trim().is_empty(),
            Item::Box(_) => true,
        }) else {
            return;
        };
        let Item::Text(run) = &out[i] else {
            return;
        };
        let decls = self.sheet.matching(self.state, id, Some("first-letter"));
        if decls.is_empty() {
            return;
        }
        let text = run.text.clone();
        let lead = text.len() - text.trim_start().len();
        let rest = &text[lead..];
        let punct = |c: char| c.is_ascii_punctuation() || "«»“”„‘’".contains(c);
        let mut end = 0;
        let mut letter = false;
        for (j, c) in rest.char_indices() {
            if punct(c) {
                end = j + c.len_utf8();
            } else if !letter && !c.is_whitespace() {
                letter = true;
                end = j + c.len_utf8();
            } else {
                break;
            }
        }
        let fl = Rc::new(compute("span", &decls, &[], &run.style, self.env));
        let base = run.style.clone();
        let mut parts = Vec::new();
        if lead > 0 {
            parts.push(Item::Text(Run::new(text[..lead].to_owned(), base.clone())));
        }
        if fl.initial_letter >= 1.0 {
            // Drop cap: harf chapga suzuvchi blok, N qator balandligida.
            let n = fl.initial_letter;
            let lh = base.line_height;
            let mut ds = (*fl).clone();
            ds.display = Display::Block;
            ds.float = 1 + u8::from(base.rtl);
            ds.line_height = n * lh;
            ds.lh_factor = None;
            ds.font_size = ((n - 1.0) * lh + base.font_size * 0.72) / 0.72;
            ds.margin[1] = crate::style::Len::px(base.font_size * 0.15);
            ds.margin[3] = crate::style::Len::px(0.0);
            let ds = Rc::new(ds);
            let para = LBox::new(
                None,
                Rc::new(anonymous(&ds)),
                Kind::Para {
                    runs: vec![Run::new(rest[..end].to_owned(), ds.clone())],
                    lines: Vec::new(),
                },
            );
            let mut cap = LBox::new(None, ds, Kind::Block);
            cap.children.push(para);
            parts.push(Item::Box(cap));
        } else {
            parts.push(Item::Text(Run::new(rest[..end].to_owned(), fl)));
        }
        if end < rest.len() {
            parts.push(Item::Text(Run::new(rest[end..].to_owned(), base)));
        }
        out.splice(i..=i, parts);
    }

    /// `::first-line`: blokning birinchi paragrafidagi har run uchun nusxa —
    /// birinchi qatorda shu uslub (rang, shrift, harf oralig'i, bezak) ishlatiladi.
    fn first_line(&self, id: NodeId, style: &Rc<Style>, kids: &mut [LBox]) {
        let Some(LBox {
            kind: Kind::Para { runs, .. },
            ..
        }) = kids.first_mut()
        else {
            return;
        };
        let decls = self.sheet.matching(self.state, id, Some("first-line"));
        if decls.is_empty() {
            return;
        }
        let fl = compute("span", &decls, &[], style, self.env);
        let n = runs.len();
        for i in 0..n {
            if runs[i].atom.is_some() || runs[i].alt_of.is_some() {
                continue;
            }
            let mut st = (*runs[i].style).clone();
            if fl.color != style.color {
                st.color = fl.color;
            }
            if fl.font_size != style.font_size {
                st.font_size = fl.font_size;
                st.line_height = st.line_height.max(fl.line_height);
            }
            if fl.weight != style.weight {
                st.weight = fl.weight;
            }
            if fl.italic != style.italic {
                st.italic = fl.italic;
            }
            if fl.letter_spacing != style.letter_spacing {
                st.letter_spacing = fl.letter_spacing;
            }
            if fl.deco != style.deco {
                st.deco = fl.deco;
            }
            let r = &runs[i];
            let alt = Run {
                boxed: r.boxed.clone(),
                spacer: r.spacer,
                node: r.node,
                alt_of: Some(i),
                ..Run::new(String::new(), Rc::new(st))
            };
            runs[i].first_line = Some(runs.len());
            runs.push(alt);
        }
    }

    /// `counter-reset` → `counter-set` → `counter-increment` (CSS tartibi).
    fn counter_ops(&self, ops: &[crate::style::CounterOp], scope: NodeId) {
        let mut cs = self.counters.borrow_mut();
        for kind in 0..3 {
            for (_, name, n) in ops.iter().filter(|o| o.0 == kind) {
                let found = cs.iter().rposition(|c| c.0 == *name);
                match (kind, found) {
                    // Aka-uka reset — o'sha hisoblagich qayta boshlanadi.
                    (0, Some(i)) if cs[i].2 == scope => cs[i].1 = *n,
                    // Yangi hisoblagich (reset bo'lmasa — 0 dan, so'ng amal).
                    (0, _) | (_, None) => cs.push((name.clone(), *n, scope)),
                    (1, Some(i)) => cs[i].1 = *n,
                    (_, Some(i)) => cs[i].1 += *n,
                }
            }
        }
    }

    /// Bolalar qutilari: flex ichida har bir matn/inline — alohida element,
    /// blok ichida ketma-ket matn va inline elementlar bitta paragrafga yig'iladi.
    fn children(&self, id: NodeId, style: &Rc<Style>, flex: bool) -> Vec<LBox> {
        self.children_with(id, style, flex, None)
    }

    fn children_with(
        &self,
        id: NodeId,
        style: &Rc<Style>,
        flex: bool,
        prefix: Option<Run>,
    ) -> Vec<LBox> {
        let mut items = self.items(id, style);
        if let Some(r) = prefix {
            items.insert(0, Item::Text(r));
        }
        let mut out = Vec::new();
        let mut runs: Vec<Run> = Vec::new();
        // Matn ichidagi atomlar (inline-block, rasm): paragrafning bolalari bo'ladi.
        let mut atoms: Vec<LBox> = Vec::new();
        let flush = |runs: &mut Vec<Run>, atoms: &mut Vec<LBox>, out: &mut Vec<LBox>| {
            // Atomlar orasidagi bo'shliq (`<b1/> <b2/>`) — matn sifatida qoladi.
            let first = runs.iter().position(|r| r.atom.is_some());
            let last = runs.iter().rposition(|r| r.atom.is_some());
            let spaced = matches!((first, last), (Some(a), Some(z))
                if runs[a..z].iter().any(|r| r.atom.is_none() && !r.text.is_empty()));
            if !spaced
                && runs
                    .iter()
                    .all(|r| r.atom.is_some() || r.text.trim().is_empty())
            {
                // Matnsiz — atomlar oddiy qutilar (blok qatori ularni teradi).
                runs.clear();
                out.append(atoms);
                return;
            }
            let anon = Rc::new(anonymous(style));
            let mut p = LBox::new(
                None,
                anon,
                Kind::Para {
                    runs: std::mem::take(runs),
                    lines: Vec::new(),
                },
            );
            p.children = std::mem::take(atoms);
            out.push(p);
        };
        for item in items {
            match item {
                Item::Text(run) => {
                    runs.push(run);
                    if flex {
                        flush(&mut runs, &mut atoms, &mut out);
                    }
                }
                Item::Box(b) if b.style.display == Display::Inline && !flex => {
                    // Inline element (span): matni paragrafga qo'shiladi.
                    collect_runs(b, &mut runs, &mut atoms);
                }
                Item::Box(b) if b.style.inline_block && !flex && !b.style.out_of_flow() => {
                    runs.push(Run::atom(atoms.len(), style.clone(), b.style.valign));
                    atoms.push(b);
                }
                Item::Box(mut b) => {
                    flush(&mut runs, &mut atoms, &mut out);
                    if b.style.display == Display::Inline {
                        // Flex ichida inline element bloklashadi: matni — paragraf.
                        let mut inner = Vec::new();
                        let style = b.style.clone();
                        let mut kids = Vec::new();
                        for k in std::mem::take(&mut b.children) {
                            collect_runs(k, &mut inner, &mut kids);
                        }
                        if !inner
                            .iter()
                            .all(|r| r.atom.is_some() || r.text.trim().is_empty())
                        {
                            let mut p = LBox::new(
                                None,
                                Rc::new(anonymous(&style)),
                                Kind::Para {
                                    runs: inner,
                                    lines: Vec::new(),
                                },
                            );
                            p.children = std::mem::take(&mut kids);
                            kids.push(p);
                        }
                        b.children = kids;
                        b.kind = Kind::Block;
                    }
                    out.push(b);
                }
            }
        }
        flush(&mut runs, &mut atoms, &mut out);
        out
    }
}

/// `<progress value max>` / `<meter value min max low high optimum>` qiymatlari.
fn meter_control(dom: &Dom, id: NodeId) -> Control {
    let num = |name: &str| -> Option<f32> {
        dom.prop(id, name)
            .or_else(|| dom.attr(id, name))
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
    };
    if dom.tag(id) == "progress" {
        let max = num("max").filter(|m| *m > 0.0).unwrap_or(1.0);
        return Control::Meter {
            fill: num("value").map(|v| (v / max).clamp(0.0, 1.0)),
            color: None,
        };
    }
    let min = num("min").unwrap_or(0.0);
    let max = num("max").unwrap_or(1.0).max(min);
    let value = num("value").unwrap_or(0.0).clamp(min, max);
    let low = num("low").unwrap_or(min).clamp(min, max);
    let high = num("high").unwrap_or(max).clamp(low, max);
    let optimum = num("optimum").unwrap_or((min + max) / 2.0).clamp(min, max);
    let region = |v: f32| -> i32 {
        if v < low {
            0
        } else if v > high {
            2
        } else {
            1
        }
    };
    // Optimum hududida — yashil; qo'shni hududda — sariq; qarama-qarshida — qizil.
    let (o, v) = (region(optimum), region(value));
    let color = match (o - v).abs() {
        0 => Color::rgb(16, 124, 16),
        1 if o == 1 || v == 1 => Color::rgb(255, 185, 0),
        _ => Color::rgb(196, 43, 28),
    };
    let span = max - min;
    Control::Meter {
        fill: Some(if span > 0.0 {
            (value - min) / span
        } else {
            0.0
        }),
        color: Some(color),
    }
}

/// Ro'yxat raqami tanlangan ko'rinishda: 4 — 1, 5 — 01, 6/7 — a/A, 8/9 — i/I, 10 — α.
fn counter_text(n: i64, kind: u8) -> String {
    let alpha = |n: i64, base: &[char]| -> String {
        if n <= 0 {
            return n.to_string();
        }
        let mut n = n;
        let mut out = Vec::new();
        while n > 0 {
            n -= 1;
            out.push(base[(n % base.len() as i64) as usize]);
            n /= base.len() as i64;
        }
        out.iter().rev().collect()
    };
    match kind {
        5 if (0..10).contains(&n) => format!("0{n}"),
        6 | 7 => {
            let s = alpha(n, &('a'..='z').collect::<Vec<_>>());
            if kind == 7 { s.to_uppercase() } else { s }
        }
        8 | 9 if (1..4000).contains(&n) => {
            let table = [
                (1000, "m"),
                (900, "cm"),
                (500, "d"),
                (400, "cd"),
                (100, "c"),
                (90, "xc"),
                (50, "l"),
                (40, "xl"),
                (10, "x"),
                (9, "ix"),
                (5, "v"),
                (4, "iv"),
                (1, "i"),
            ];
            let mut n = n;
            let mut s = String::new();
            for (v, r) in table {
                while n >= v {
                    s.push_str(r);
                    n -= v;
                }
            }
            if kind == 9 { s.to_uppercase() } else { s }
        }
        10 => alpha(n, &"αβγδεζηθικλμνξοπρστυφχψω".chars().collect::<Vec<_>>()),
        100.. => crate::style::counter_style(kind).map_or_else(
            || n.to_string(),
            |cs| crate::style::custom_counter_text(n, &cs),
        ),
        _ => n.to_string(),
    }
}

/// `content` qiymati: satrlar (`"\2022 "` kabi escape'lar bilan), `attr(x)`,
/// `open-quote`/`close-quote`, `counter()`/`counters()`; `url()` — bo'sh.
fn content_text(dom: &Dom, id: NodeId, v: &str, counters: &[(Rc<str>, i64, NodeId)]) -> String {
    let mut out = String::new();
    let b: Vec<char> = v.chars().collect();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == '"' || c == '\'' {
            i += 1;
            while i < b.len() && b[i] != c {
                if b[i] == '\\' && i + 1 < b.len() {
                    i += 1;
                    let hex: String = b[i..]
                        .iter()
                        .take(6)
                        .take_while(|h| h.is_ascii_hexdigit())
                        .collect();
                    if hex.is_empty() {
                        out.push(b[i]);
                        i += 1;
                    } else {
                        if let Some(ch) =
                            u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)
                        {
                            out.push(ch);
                        }
                        i += hex.len();
                        // Escape'dan keyingi bitta bo'shliq — uning qismi.
                        if b.get(i) == Some(&' ') {
                            i += 1;
                        }
                    }
                    continue;
                }
                out.push(b[i]);
                i += 1;
            }
            i += 1;
            continue;
        }
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        // Funksiya yoki kalit so'z.
        let start = i;
        while i < b.len() && !b[i].is_whitespace() && b[i] != '(' {
            i += 1;
        }
        let word: String = b[start..i].iter().collect();
        let mut arg = String::new();
        if b.get(i) == Some(&'(') {
            i += 1;
            while i < b.len() && b[i] != ')' {
                arg.push(b[i]);
                i += 1;
            }
            i += 1;
        }
        match word.as_str() {
            "attr" => out.push_str(dom.attr(id, arg.trim()).unwrap_or("")),
            "counter" | "counters" => {
                // `counter(nom, uslub)` / `counters(nom, "ajratgich", uslub)`.
                let args: Vec<&str> = split_args(&arg);
                let name = args.first().copied().unwrap_or("");
                let (sep, kind) = if word == "counters" {
                    (args.get(1).map(|s| unquote(s)), args.get(2))
                } else {
                    (None, args.get(1))
                };
                let kind = kind.and_then(|k| crate::style::list_kind(k)).unwrap_or(4);
                let fmt = |n: i64| match kind {
                    0 => String::new(),
                    1 => "•".into(),
                    2 => "◦".into(),
                    3 => "▪".into(),
                    _ => counter_text(n, kind),
                };
                let vals: Vec<i64> = counters
                    .iter()
                    .filter(|c| &*c.0 == name)
                    .map(|c| c.1)
                    .collect();
                match sep {
                    Some(sep) => {
                        let all: Vec<String> = if vals.is_empty() {
                            vec![fmt(0)]
                        } else {
                            vals.iter().map(|n| fmt(*n)).collect()
                        };
                        out.push_str(&all.join(&sep));
                    }
                    None => out.push_str(&fmt(vals.last().copied().unwrap_or(0))),
                }
            }
            // Haqiqiy belgilar chaqiruvchida (`quotes` va daraja bo'yicha) qo'yiladi.
            "open-quote" => out.push('\u{E000}'),
            "close-quote" => out.push('\u{E001}'),
            _ => {}
        }
    }
    out
}

/// Funksiya argumentlari: vergul bilan (qo'shtirnoq ichidagisi hisobga olinmaydi).
fn split_args(arg: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut start, mut quote) = (0, None);
    for (i, c) in arg.char_indices() {
        match (c, quote) {
            ('"' | '\'', None) => quote = Some(c),
            (q, Some(o)) if q == o => quote = None,
            (',', None) => {
                out.push(arg[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(arg[start..].trim());
    out
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    let inner = s
        .strip_prefix('"')
        .and_then(|t| t.strip_suffix('"'))
        .or_else(|| s.strip_prefix('\'').and_then(|t| t.strip_suffix('\'')))
        .unwrap_or(s);
    inner.to_owned()
}

/// `text-transform: capitalize`: har so'zning birinchi harfi katta.
fn capitalize(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut start = true;
    for c in t.chars() {
        if start && c.is_alphabetic() {
            out.extend(c.to_uppercase());
            start = false;
        } else {
            out.push(c);
            if c.is_whitespace() || c == '-' {
                start = true;
            } else if c.is_alphanumeric() {
                start = false;
            }
        }
    }
    out
}

/// Inline qutini matn bo'laklariga yoyadi; inline bo'lmagan ichki qutilar alohida qoladi.
/// Inline elementning matni (va atomlari) paragrafga; `boxes` — paragraf atomlari.
fn collect_runs(b: LBox, runs: &mut Vec<Run>, boxes: &mut Vec<LBox>) {
    match b.kind {
        Kind::Para { runs: r, .. } => {
            // Ichki paragrafning atom indekslari — umumiy ro'yxatga suriladi.
            let off = boxes.len();
            runs.extend(r.into_iter().map(|mut x| {
                x.atom = x.atom.map(|i| i + off);
                x
            }));
            boxes.extend(b.children);
        }
        _ if b.style.display == Display::Inline => {
            let style = b.style;
            let painted = style.bg.is_visible();
            let pad = style.padding.map(|p| p.or0(0.0));
            let mar = style.margin.map(|m| m.or0(0.0));
            let (bl, br) = (style.border[3], style.border[1]);
            if mar[3] > 0.0 {
                runs.push(Run::spacer(mar[3], style.clone(), None));
            }
            let start = runs.len();
            if pad[3] + bl > 0.0 {
                runs.push(Run::spacer(pad[3] + bl, style.clone(), None));
            }
            for c in b.children {
                collect_runs(c, runs, boxes);
            }
            if pad[1] + br > 0.0 {
                runs.push(Run::spacer(pad[1] + br, style.clone(), None));
            }
            if painted {
                for r in &mut runs[start..] {
                    r.boxed.get_or_insert_with(|| style.clone());
                }
            }
            if let Some(n) = b.node.filter(|_| style.visible && style.pointer_events) {
                for r in &mut runs[start..] {
                    r.node.get_or_insert(n);
                }
            }
            if mar[1] > 0.0 {
                runs.push(Run::spacer(mar[1], style.clone(), None));
            }
        }
        _ => {
            let parent = Rc::new(anonymous(&b.style));
            runs.push(Run::atom(boxes.len(), parent, b.style.valign));
            boxes.push(b);
        }
    }
}

// ───────────────────────────── Chizish ─────────────────────────────

/// Bosish maydoni (CSS px, oyna koordinatalari).
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub node: NodeId,
    /// Sichqoncha kursori (`Auto` hal qilingan).
    pub cursor: crate::style::Cursor,
    pub rect: Rect,
    pub clip: Clip,
    pub scroll: bool,
}

/// Chizilgan matn bo'lagi (sahifa matnini belgilash uchun). O'lchamlar — ekran CSS px.
#[derive(Clone, Debug)]
pub struct TextFrag {
    /// Paragraf qutisining elementi (bo'lmasligi mumkin).
    pub node: Option<NodeId>,
    /// Paragraf va undagi qator tartib raqami — nusxalashda ajratgich uchun.
    pub para: usize,
    pub line: usize,
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Belgilar chegaralari (`x` dan), `text.chars().count() + 1` ta.
    pub stops: Vec<f32>,
    /// Kesish ichida ko'rinadimi.
    pub visible: bool,
    /// Belgilash mumkinmi (tugma va havolalar matni — yo'q: `cursor: pointer`).
    pub selectable: bool,
}

/// Sahifadagi belgilash: (bo'lak, belgi) dan (bo'lak, belgi) gacha va fon rangi.
pub type DocSel = ((usize, usize), (usize, usize), Color);

pub struct Painter<'a> {
    pub canvas: &'a mut Canvas,
    pub fonts: &'a Fonts,
    /// Ekran zichligi: 1 CSS px = `k` piksel.
    pub k: f32,
    pub hits: Vec<Hit>,
    pub focus: Option<NodeId>,
    pub scroll: &'a HashMap<NodeId, f32>,
    /// Gorizontal siljishlar (`overflow-x: auto`).
    pub scroll_x: &'a HashMap<NodeId, f32>,
    /// Joriy transformatsiya (`scale`): piksel = css · k · s + o.
    pub xf: Xf,
    pub text_stops: Vec<TextStops>,
    /// Joriy qutining `corner-shape` i (`rrect` uchun).
    pub corner: u8,
    /// Slayderlar: tugun, tutqich markazining eng chap o'rni va yo'l uzunligi (CSS px).
    pub ranges: Vec<(NodeId, f32, f32)>,
    /// Keyingi `paint_stack` chaqiruvida `rotate` e'tiborsiz (yashirin kanvasga
    /// chizilayotganda).
    pub no_rotate: bool,
    /// Eng yaqin aylanuvchi konteynerning ko'rinadigan yuqori cheti (CSS px,
    /// chizish koordinatalarida) — `position: sticky` uchun.
    pub port: f32,
    /// Ko'rinish oynasi (`background-attachment: fixed` uchun).
    pub view: Rect,
    /// Shu matn maydonida kursor siljigan: aylantirish uni ko'rinishga olib keladi.
    pub follow: Option<NodeId>,
    /// Ko'p qatorli maydonlar: tugun, siljish, kontent va ko'rinish balandligi.
    pub text_scroll: Vec<(NodeId, f32, f32, f32)>,
    /// `resize: vertical` textarea'lar: (tugun, padding+chegara — content-box uchun).
    pub grips: Vec<(NodeId, f32)>,
    pub frags: Vec<TextFrag>,
    pub paras: usize,
    pub doc_sel: Option<DocSel>,
    /// `background-clip: text` ota-elementning foni: matn shu bilan bo'yaladi.
    pub text_paint: Option<TextPaint>,
}

/// Matn foni (`background-clip: text`): gradient yoki tekis rang.
#[derive(Clone)]
pub enum TextPaint {
    Shader(crate::raster::Shader),
    Color(Color),
}

/// Matn maydoni: tugun, har bir belgi chegarasining (x, qator yuqorisi) o'rni
/// (CSS px) va qator balandligi.
pub type TextStops = (NodeId, Vec<(f32, f32)>, f32);

/// Chizish natijasi: bosish maydonlari va boshqaruv elementlari geometriyasi.
pub struct Painted {
    pub hits: Vec<Hit>,
    pub text_stops: Vec<TextStops>,
    pub ranges: Vec<(NodeId, f32, f32)>,
    pub text_scroll: Vec<(NodeId, f32, f32, f32)>,
    /// `resize: vertical` textarea'lar: (tugun, padding+chegara — content-box uchun).
    pub grips: Vec<(NodeId, f32)>,
    pub frags: Vec<TextFrag>,
}

/// `<input type=range>`: (min, max, qadam, qiymat).
pub fn range_values(dom: &Dom, id: NodeId) -> (f32, f32, f32, f32) {
    let num = |name: &str, default: f32| {
        dom.prop(id, name)
            .or_else(|| dom.attr(id, name))
            .and_then(|v| v.trim().parse::<f32>().ok())
            .unwrap_or(default)
    };
    let (min, max) = (num("min", 0.0), num("max", 100.0));
    let step = num("step", 1.0).max(1e-6);
    let value = num("value", (min + max) / 2.0).clamp(min, max.max(min));
    (min, max, step, value)
}

/// Masshtab + siljish (piksellarda).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Xf {
    pub sx: f32,
    pub sy: f32,
    pub ox: f32,
    pub oy: f32,
}

impl Xf {
    pub const IDENTITY: Xf = Xf {
        sx: 1.0,
        sy: 1.0,
        ox: 0.0,
        oy: 0.0,
    };
}

struct Layer<'b> {
    z: i32,
    port: f32,
    order: usize,
    b: &'b LBox,
    lx: f32,
    ly: f32,
    px: f32,
    py: f32,
    clip: Clip,
    opacity: f32,
}

impl Painter<'_> {
    /// CSS x → piksel x (transformatsiya bilan).
    fn dx(&self, x: f32) -> f32 {
        x * self.k * self.xf.sx + self.xf.ox
    }

    fn dy(&self, y: f32) -> f32 {
        y * self.k * self.xf.sy + self.xf.oy
    }

    /// Uzunliklar uchun (radius, chiziq qalinligi, shrift): kichik masshtab.
    fn km(&self) -> f32 {
        self.k * self.xf.sx.min(self.xf.sy)
    }

    fn clip_of(&self, x: f32, y: f32, w: f32, h: f32) -> Clip {
        Clip {
            x0: self.dx(x).floor() as i32,
            y0: self.dy(y).floor() as i32,
            x1: self.dx(x + w).ceil() as i32,
            y1: self.dy(y + h).ceil() as i32,
        }
    }

    pub fn paint_root(&mut self, root: &LBox, viewport: Rect) {
        self.view = viewport;
        let clip = self.clip_of(0.0, 0.0, viewport.w, viewport.h);
        self.paint_stack(root, 0.0, 0.0, 0.0, 0.0, clip, 1.0);
    }

    /// Bitta "qatlam" (stacking context): o'zi va oqimdagi avlodlari, keyin
    /// joylashgan avlodlar `z-index` tartibida.
    #[allow(clippy::too_many_arguments)]
    fn paint_stack(
        &mut self,
        b: &LBox,
        lx: f32,
        ly: f32,
        px: f32,
        py: f32,
        clip: Clip,
        opacity: f32,
    ) {
        // Guruh shaffofligi (`opacity < 1`): butun qatlam to'liq chiziladi, keyin
        // oldingi rasm bilan bir marta aralashtiriladi — ichki elementlar bir-biri
        // orqali ko'rinmaydi (brauzerdagidek).
        let own = b.style.opacity;
        let group = own < 0.997 && opacity * own > 0.003;
        let before = group.then(|| self.canvas.px.clone());
        // paint_tree o'z shaffofligini ko'paytiradi; guruhda uni bekor qilamiz.
        let inner = if group { opacity / own } else { opacity };
        // `rotate`: qatlam yashirin kanvaslarda chiziladi, keyin aylantiriladi.
        let linear = if std::mem::take(&mut self.no_rotate) {
            None
        } else {
            b.style.linear()
        };
        if let Some(m) = linear {
            self.paint_rotated(b, (lx, ly, px, py), clip, opacity, m);
            return;
        }
        // `scale`: qatlam element markaziga nisbatan kattalashadi/kichrayadi.
        let saved_xf = self.xf;
        let (fx, fy) = b.style.scale;
        if (fx, fy) != (1.0, 1.0) {
            let cx = px + b.style.translate.0.or0(b.w) + b.style.origin.0.or0(b.w);
            let cy = py + b.style.translate.1.or0(b.h) + b.style.origin.1.or0(b.h);
            let old = self.xf;
            self.xf = Xf {
                sx: old.sx * fx,
                sy: old.sy * fy,
                ox: old.ox + cx * self.k * old.sx * (1.0 - fx),
                oy: old.oy + cy * self.k * old.sy * (1.0 - fy),
            };
        }
        let mut layers = Vec::new();
        self.paint_tree(b, lx, ly, px, py, clip, inner, &mut layers, true);
        layers.sort_by_key(|l| (l.z, l.order));
        let port = self.port;
        for l in layers {
            self.port = l.port;
            self.paint_stack(l.b, l.lx, l.ly, l.px, l.py, l.clip, l.opacity);
        }
        self.port = port;
        self.xf = saved_xf;
        if let Some(before) = before {
            self.canvas.blend_with(&before, own, clip);
        }
    }

    fn paint_rotated(
        &mut self,
        b: &LBox,
        (lx, ly, px, py): (f32, f32, f32, f32),
        clip: Clip,
        opacity: f32,
        m: [f32; 4],
    ) {
        let (w, h) = (self.canvas.w, self.canvas.h);
        let full = self.canvas.full();
        let mut layers = [
            Canvas::new(w, h, Color::BLACK),
            Canvas::new(w, h, Color::WHITE),
        ];
        let mut hits = Vec::new();
        let mut stops = Vec::new();
        for (i, canvas) in layers.iter_mut().enumerate() {
            let mut sub = Painter {
                canvas,
                fonts: self.fonts,
                k: self.k,
                hits: Vec::new(),
                focus: self.focus,
                scroll: self.scroll,
                scroll_x: self.scroll_x,
                xf: self.xf,
                text_stops: Vec::new(),
                corner: 0,
                ranges: Vec::new(),
                no_rotate: true,
                port: self.port,
                view: self.view,
                follow: self.follow,
                text_scroll: Vec::new(),
                grips: Vec::new(),
                frags: Vec::new(),
                paras: self.paras,
                doc_sel: None,
                text_paint: None,
            };
            sub.paint_stack(b, lx, ly, px, py, full, opacity);
            if i == 0 {
                hits = sub.hits;
                stops = sub.text_stops;
                self.text_scroll.extend(sub.text_scroll);
                self.grips.extend(sub.grips);
                self.frags.extend(sub.frags);
                self.paras = sub.paras;
                self.ranges.extend(sub.ranges);
            }
        }
        // Aylanish markazi — element markazi (piksellarda).
        let cx = self.dx(px + b.style.translate.0.or0(b.w) + b.style.origin.0.or0(b.w));
        let cy = self.dy(py + b.style.translate.1.or0(b.h) + b.style.origin.1.or0(b.h));
        self.canvas
            .composite_linear(&layers[0], &layers[1], (cx, cy), m, clip);
        // Bosish maydonlari: o'zgartirilgan to'rtburchakni o'rab turuvchi quti.
        let (ccx, ccy) = (cx / self.k, cy / self.k);
        for mut hit in hits {
            let r = hit.rect;
            let pts = [
                (r.x, r.y),
                (r.x + r.w, r.y),
                (r.x, r.y + r.h),
                (r.x + r.w, r.y + r.h),
            ]
            .map(|(x, y)| {
                let (dx, dy) = (x - ccx, y - ccy);
                (ccx + m[0] * dx + m[1] * dy, ccy + m[2] * dx + m[3] * dy)
            });
            let x0 = pts.iter().map(|p| p.0).fold(f32::MAX, f32::min);
            let y0 = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min);
            let x1 = pts.iter().map(|p| p.0).fold(f32::MIN, f32::max);
            let y1 = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max);
            hit.rect = Rect {
                x: x0,
                y: y0,
                w: x1 - x0,
                h: y1 - y0,
            };
            hit.clip = clip;
            self.hits.push(hit);
        }
        self.text_stops.extend(stops);
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_tree<'b>(
        &mut self,
        b: &'b LBox,
        lx: f32,
        ly: f32,
        px: f32,
        py: f32,
        clip: Clip,
        opacity: f32,
        layers: &mut Vec<Layer<'b>>,
        is_root: bool,
    ) {
        // `mix-blend-mode`: element (avlodlari bilan) chizilgach, orqa fon bilan aralashadi.
        // Alohida qatlam bo'ladigan element — o'z qatlamida (is_root bilan) aralashadi.
        let st = &b.style;
        let layered = !is_root
            && (st.position != Position::Static
                || st.opacity < 0.997
                || st.scale != (1.0, 1.0)
                || st.rotate != 0.0
                || st.skew != (0.0, 0.0));
        if b.style.blend != 0 && !layered {
            let area = clip.intersect(self.canvas.full());
            if !area.is_empty() {
                let before = self.canvas.copy_rect(area);
                let mode = b.style.blend;
                self.paint_tree_filtered(b, lx, ly, px, py, clip, opacity, layers, is_root);
                self.canvas.blend_mode(area, &before, mode);
                return;
            }
        }
        self.paint_tree_filtered(b, lx, ly, px, py, clip, opacity, layers, is_root);
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_tree_filtered<'b>(
        &mut self,
        b: &'b LBox,
        lx: f32,
        ly: f32,
        px: f32,
        py: f32,
        clip: Clip,
        opacity: f32,
        layers: &mut Vec<Layer<'b>>,
        is_root: bool,
    ) {
        // `filter`: element (avlodlari bilan) chizgan piksellarga keyin qo'llanadi.
        let filtered = b.style.filter.filter(|_| {
            is_root || b.style.position == Position::Static && b.style.opacity >= 0.997
        });
        let Some(f) = filtered else {
            self.paint_tree_inner(b, lx, ly, px, py, clip, opacity, layers, is_root);
            return;
        };
        let k = self.km();
        // Xiralik va soya element qutisidan tashqariga chiqadi.
        let mut grow = 3.0 * f.blur / 2.0;
        if let Some(d) = f.drop {
            grow = grow.max(3.0 * d.blur / 2.0 + d.x.abs().max(d.y.abs()));
        }
        let (tx, ty) = (b.style.translate.0.or0(b.w), b.style.translate.1.or0(b.h));
        let area = clip
            .intersect(self.clip_of(
                px + tx - grow,
                py + ty - grow,
                b.w + 2.0 * grow,
                b.h + 2.0 * grow,
            ))
            .intersect(self.canvas.full());
        if area.is_empty() {
            self.paint_tree_inner(b, lx, ly, px, py, clip, opacity, layers, is_root);
            return;
        }
        let before = self.canvas.copy_rect(area);
        self.paint_tree_inner(b, lx, ly, px, py, clip, opacity, layers, is_root);
        // CSS: blur radiusi = σ (`filter: blur()` — standart og'ish).
        let op = crate::raster::FilterOp {
            matrix: f.matrix,
            alpha: f.alpha,
            blur: f.blur * k,
            drop: f.drop.map(|d| {
                (
                    (d.x * k).round() as i32,
                    (d.y * k).round() as i32,
                    d.blur / 2.0 * k,
                    d.color.with_alpha(opacity),
                )
            }),
        };
        self.canvas.apply_filter(area, &before, &op);
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_tree_inner<'b>(
        &mut self,
        b: &'b LBox,
        lx: f32,
        ly: f32,
        px: f32,
        py: f32,
        clip: Clip,
        opacity: f32,
        layers: &mut Vec<Layer<'b>>,
        is_root: bool,
    ) {
        let s = &b.style;
        // Joylashgan element va shaffof element — alohida qatlam (stacking context).
        if !is_root
            && (s.position != Position::Static
                || s.opacity < 0.997
                || s.scale != (1.0, 1.0)
                || s.rotate != 0.0
                || s.skew != (0.0, 0.0))
        {
            let order = layers.len();
            layers.push(Layer {
                port: self.port,
                z: if s.position == Position::Static {
                    0
                } else {
                    s.z
                },
                order,
                b,
                lx,
                ly,
                px,
                py,
                clip,
                opacity,
            });
            return;
        }
        // Shaffof element chizilmaydi, lekin bosiladi (brauzerdagidek).
        let opacity = opacity * s.opacity;
        let painted = opacity > 0.003;
        // `transform: translate()` — faqat chizish va bosish joyini suradi.
        let (px, py) = (px + s.translate.0.or0(b.w), py + s.translate.1.or0(b.h));
        if s.visible
            && s.pointer_events
            && let Some(node) = b.node
        {
            let cursor = match (s.cursor, &b.kind) {
                (Cursor::Auto, Kind::Control(Control::Text { .. })) => Cursor::Text,
                (Cursor::Auto, _) => Cursor::Default,
                (c, _) => c,
            };
            self.hits.push(Hit {
                node,
                cursor,
                rect: Rect {
                    x: self.dx(px) / self.k,
                    y: self.dy(py) / self.k,
                    w: b.w * self.xf.sx,
                    h: b.h * self.xf.sy,
                },
                clip,
                scroll: s.scroll && b.content_bottom > b.h + 0.5,
            });
        }
        if let Kind::Para { runs, lines } = &b.kind
            && s.visible
        {
            self.inline_hits(runs, lines, px, py, clip);
        }
        // `clip-path`: o'zi va avlodlari shu shakl niqobi ichida.
        let outer_mask = self.canvas.clip_mask.clone();
        let mut clip = clip;
        if let Some(shape) = &s.clip_path {
            let p = self.clip_path(shape, px, py, b.w, b.h);
            match crate::raster::rasterize(&p, clip.intersect(self.canvas.full())) {
                Some(m) => {
                    clip = clip.intersect(Clip {
                        x0: m.x,
                        y0: m.y,
                        x1: m.x + m.w as i32,
                        y1: m.y + m.h as i32,
                    });
                    let m = match &outer_mask {
                        Some(o) => m.intersect(o),
                        None => m,
                    };
                    self.canvas.clip_mask = Some(Rc::new(m));
                }
                None => return,
            }
        }
        // `background-clip: text`: fon to'rtburchak emas — avlodlar matni bo'yog'i.
        let saved_paint = self.text_paint.clone();
        if s.bg_clip_text {
            if let Some(g) = &s.gradient {
                self.text_paint = Some(TextPaint::Shader(self.shader(g, px, py, b.w, b.h)));
            } else if s.bg.is_visible() {
                self.text_paint = Some(TextPaint::Color(s.bg));
            }
        }
        if s.visible && painted {
            self.paint_box(b, px, py, clip, opacity);
            if let Some(m) = &b.marker {
                self.paint_marker(b, m, px, py, clip, opacity);
            }
        } else {
            // Ko'rinmasa ham bosish uchun matn chegaralari kerak.
            self.record_stops(b, px, py);
        }
        let mut child_clip = clip;
        if s.overflow_clip {
            let bw = s.border;
            child_clip = clip.intersect(self.clip_of(
                px + bw[3],
                py + bw[0],
                b.w - bw[1] - bw[3],
                b.h - bw[0] - bw[2],
            ));
        }
        // Aylantirish (hujjatniki ham — ildiz tugun kaliti bilan).
        let scroll = b
            .node
            .and_then(|n| self.scroll.get(&n))
            .copied()
            .unwrap_or(0.0);
        let scroll_x = b
            .node
            .and_then(|n| self.scroll_x.get(&n))
            .copied()
            .unwrap_or(0.0);
        if child_clip.is_empty() && s.overflow_clip {
            self.canvas.clip_mask = outer_mask;
            self.text_paint = saved_paint;
            return;
        }
        // Yumaloq burchakli kesish: bolalar ham burchakdan chiqmaydi.
        let saved_mask = self.canvas.clip_mask.clone();
        if s.overflow_clip && s.radius.iter().any(|r| *r > 0.0) {
            let bw = s.border;
            let mut p = Path::new();
            let inner_r = s.radius.map(|r| (r - bw[0].max(bw[3])).max(0.0));
            self.rrect(
                &mut p,
                px + bw[3],
                py + bw[0],
                b.w - bw[1] - bw[3],
                b.h - bw[0] - bw[2],
                inner_r,
                false,
            );
            if let Some(m) = crate::raster::rasterize(&p, child_clip) {
                let m = match &saved_mask {
                    Some(outer) => m.intersect(outer),
                    None => m,
                };
                self.canvas.clip_mask = Some(Rc::new(m));
            }
        }
        // Aylanuvchi element: avlodlari uchun "ko'rinish oynasi" shu yerdan boshlanadi.
        let saved_port = self.port;
        if s.scroll {
            self.port = py + s.border[0];
        }
        for c in &b.children {
            let (clx, cly) = (lx + c.x, ly + c.y);
            let (cpx, mut cpy) = if c.style.position == Position::Fixed {
                (clx, cly)
            } else {
                (px + c.x - scroll_x, py + c.y - scroll)
            };
            // `position: relative`: top/left (yoki bottom/right) bo'yicha surish —
            // joyi oqimda saqlanadi, faqat chizish va bosish joyi siljiydi.
            let mut cpx = cpx;
            if c.style.position == Position::Relative && !c.style.sticky {
                let ins = c.style.inset;
                let dx = ins[3]
                    .resolve(b.w)
                    .or_else(|| ins[1].resolve(b.w).map(|r| -r))
                    .unwrap_or(0.0);
                let dy = ins[0]
                    .resolve(b.h)
                    .or_else(|| ins[2].resolve(b.h).map(|v| -v))
                    .unwrap_or(0.0);
                cpx += dx;
                cpy += dy;
            }
            // `position: sticky`: ko'rinish oynasining yuqorisiga yopishadi, lekin
            // ota-element kontentidan chiqmaydi.
            if c.style.sticky
                && let Some(top) = c.style.inset[0].resolve(b.h)
            {
                let inner_bottom = if s.scroll {
                    py + s.border[0] + b.content_bottom.max(b.h) - scroll
                } else {
                    py + b.h - s.border[2]
                } - s.padding[2].or0(b.w);
                let limit = inner_bottom - c.h - c.style.margin[2].or0(b.w);
                cpy = cpy.max((self.port + top).min(limit));
            }
            let cclip = if c.style.position == Position::Fixed {
                self.clip_of(0.0, 0.0, 1e5, 1e5)
            } else {
                child_clip
            };
            self.paint_tree(c, clx, cly, cpx, cpy, cclip, opacity, layers, false);
        }
        self.port = saved_port;
        self.text_paint = saved_paint;
        self.canvas.clip_mask = saved_mask;
        if let Some((w, color, off)) = s.outline
            && w > 0.0
            && painted
        {
            let r = s.radius.map(|r| r + off + w);
            let (x, y, ww, hh) = (
                px - off - w,
                py - off - w,
                b.w + 2.0 * (off + w),
                b.h + 2.0 * (off + w),
            );
            if matches!(s.outline_style, 1 | 2) {
                // Uzuq chiziq: ramka chizuvchisi outline o'lchamida.
                let mut tmp = Style::initial();
                tmp.border_style = s.outline_style;
                tmp.border_color = color;
                tmp.radius = r;
                self.paint_dashes(x, y, ww, hh, w, &tmp, clip, opacity);
            } else {
                // double — ikki halqa (har biri qalinlikning uchdan biri).
                let rings: &[(f32, f32)] = if s.outline_style == 3 {
                    &[(0.0, w / 3.0), (w * 2.0 / 3.0, w / 3.0)]
                } else {
                    &[(0.0, w)]
                };
                let mut p = Path::new();
                for &(at, t) in rings {
                    let rr = r.map(|v| (v - at).max(0.0));
                    self.rrect(
                        &mut p,
                        x + at,
                        y + at,
                        ww - 2.0 * at,
                        hh - 2.0 * at,
                        rr,
                        false,
                    );
                    self.rrect(
                        &mut p,
                        x + at + t,
                        y + at + t,
                        ww - 2.0 * (at + t),
                        hh - 2.0 * (at + t),
                        rr.map(|v| (v - t).max(0.0)),
                        true,
                    );
                }
                self.canvas.fill_path(&p, color.with_alpha(opacity), clip);
            }
        }
        self.canvas.clip_mask = outer_mask;
    }

    /// Turli rangli tomonlar: halqa niqobi ichida har tomon — burchak diagonallari
    /// bilan ajratilgan trapetsiya.
    #[allow(clippy::too_many_arguments)]
    fn paint_border_sides(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        s: &Style,
        colors: [Color; 4],
        clip: Clip,
        opacity: f32,
    ) {
        let bw = s.border;
        let mut ring = Path::new();
        self.rrect(&mut ring, x, y, w, h, s.radius, false);
        let inner_r = [
            (s.radius[0] - bw[3].max(bw[0])).max(0.0),
            (s.radius[1] - bw[1].max(bw[0])).max(0.0),
            (s.radius[2] - bw[1].max(bw[2])).max(0.0),
            (s.radius[3] - bw[3].max(bw[2])).max(0.0),
        ];
        self.rrect(
            &mut ring,
            x + bw[3],
            y + bw[0],
            (w - bw[1] - bw[3]).max(0.0),
            (h - bw[0] - bw[2]).max(0.0),
            inner_r,
            true,
        );
        let Some(mask) = crate::raster::rasterize(&ring, clip.intersect(self.canvas.full())) else {
            return;
        };
        let saved = self.canvas.clip_mask.clone();
        let mask = match &saved {
            Some(o) => mask.intersect(o),
            None => mask,
        };
        self.canvas.clip_mask = Some(Rc::new(mask));
        // Burchaklar (TL, TR, BR, BL) va ichkariga diagonal yo'nalishlari.
        let corners = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
        let dirs = [
            (bw[3], bw[0]),
            (-bw[1], bw[0]),
            (-bw[1], -bw[2]),
            (bw[3], -bw[2]),
        ];
        let ends: Vec<(f32, f32)> = corners
            .iter()
            .zip(dirs)
            .map(|(&(cx, cy), (dx, dy))| {
                let kx = if dx.abs() > 1e-4 {
                    (w / 2.0) / dx.abs()
                } else {
                    f32::MAX
                };
                let ky = if dy.abs() > 1e-4 {
                    (h / 2.0) / dy.abs()
                } else {
                    f32::MAX
                };
                let k = kx.min(ky);
                if k == f32::MAX {
                    (cx, cy)
                } else {
                    (cx + dx * k, cy + dy * k)
                }
            })
            .collect();
        for i in 0..4 {
            if bw[i] <= 0.0 || !colors[i].is_visible() {
                continue;
            }
            let j = (i + 1) % 4;
            let mut p = Path::new();
            for (n, &(px, py)) in [corners[i], corners[j], ends[j], ends[i]]
                .iter()
                .enumerate()
            {
                let q = pt(self.dx(px), self.dy(py));
                if n == 0 {
                    p.move_to(q);
                } else {
                    p.line_to(q);
                }
            }
            p.close();
            self.canvas
                .fill_path(&p, colors[i].with_alpha(opacity), clip);
        }
        self.canvas.clip_mask = saved;
    }

    /// `clip-path` shakli → piksel yo'li (quti: CSS px).
    fn clip_path(&self, shape: &crate::style::ClipShape, x: f32, y: f32, w: f32, h: f32) -> Path {
        use crate::style::ClipShape;
        let mut p = Path::new();
        let ellipse = |p: &mut Path, cx: f32, cy: f32, rx: f32, ry: f32| {
            let n = 96;
            for i in 0..n {
                let a = i as f32 / n as f32 * std::f32::consts::TAU;
                let q = pt(
                    self.dx(x + cx + rx * a.cos()),
                    self.dy(y + cy + ry * a.sin()),
                );
                if i == 0 {
                    p.move_to(q);
                } else {
                    p.line_to(q);
                }
            }
            p.close();
        };
        match shape {
            ClipShape::Circle { r, pos } => {
                let (cx, cy) = (pos.0.or0(w), pos.1.or0(h));
                let r = match r {
                    Some(l) => l.or0(w.hypot(h) / std::f32::consts::SQRT_2),
                    None => cx.min(w - cx).min(cy).min(h - cy),
                };
                ellipse(&mut p, cx, cy, r, r);
            }
            ClipShape::Ellipse { r, pos } => {
                let (cx, cy) = (pos.0.or0(w), pos.1.or0(h));
                let (rx, ry) = match r {
                    Some((a, b)) => (a.or0(w), b.or0(h)),
                    None => (cx.min(w - cx), cy.min(h - cy)),
                };
                ellipse(&mut p, cx, cy, rx, ry);
            }
            ClipShape::Inset { edges, round } => {
                let (t, r, b, l) = (
                    edges[0].or0(h),
                    edges[1].or0(w),
                    edges[2].or0(h),
                    edges[3].or0(w),
                );
                self.rrect(
                    &mut p,
                    x + l,
                    y + t,
                    (w - l - r).max(0.0),
                    (h - t - b).max(0.0),
                    *round,
                    false,
                );
            }
            ClipShape::Polygon(pts) => {
                for (i, (px, py)) in pts.iter().enumerate() {
                    let q = pt(self.dx(x + px.or0(w)), self.dy(y + py.or0(h)));
                    if i == 0 {
                        p.move_to(q);
                    } else {
                        p.line_to(q);
                    }
                }
                p.close();
            }
        }
        p
    }

    #[allow(clippy::too_many_arguments)]
    fn rrect(&self, p: &mut Path, x: f32, y: f32, w: f32, h: f32, r: [f32; 4], ccw: bool) {
        let (kx, ky, km) = (self.k * self.xf.sx, self.k * self.xf.sy, self.km());
        p.shaped_rect(
            self.dx(x),
            self.dy(y),
            w * kx,
            h * ky,
            r.map(|v| v * km),
            ccw,
            self.corner,
        );
    }

    fn paint_box(&mut self, b: &LBox, x: f32, y: f32, clip: Clip, opacity: f32) {
        self.corner = b.style.corner_shape;
        self.paint_box_inner(b, x, y, clip, opacity);
        self.corner = 0;
    }

    fn paint_box_inner(&mut self, b: &LBox, x: f32, y: f32, clip: Clip, opacity: f32) {
        let s = &b.style;
        let (w, h) = (b.w, b.h);
        // `backdrop-filter: blur()`: oldin chizilgan (orqadagi) tasvir xiralashadi.
        if (s.backdrop_blur > 0.0 || s.backdrop_saturate != 1.0) && opacity > 0.0 {
            let area = Clip {
                x0: self.dx(x).floor() as i32,
                y0: self.dy(y).floor() as i32,
                x1: self.dx(x + w).ceil() as i32,
                y1: self.dy(y + h).ceil() as i32,
            }
            .intersect(clip);
            self.canvas
                .blur_rect(area, s.backdrop_blur * self.km() * opacity.min(1.0));
            if s.backdrop_saturate != 1.0 {
                let f = 1.0 + (s.backdrop_saturate - 1.0) * opacity.min(1.0);
                self.canvas.saturate_rect(area, f);
            }
        }
        // Soyalar (tashqi): yoyiq (spread) aniq, xiralik (blur) — keshdagi niqob bilan.
        for sh in s.shadows.iter().rev().filter(|sh| !sh.inset) {
            let grow = sh.spread;
            let color = sh.color.with_alpha(opacity);
            let r = s.radius.map(|r| (r + grow).max(0.0));
            let (sx, sy) = (x + sh.x - grow, y + sh.y - grow);
            let (sw, shh) = (w + 2.0 * grow, h + 2.0 * grow);
            if sh.blur < 0.5 {
                let mut p = Path::new();
                self.rrect(&mut p, sx, sy, sw, shh, r, false);
                self.canvas.fill_path(&p, color, clip);
                continue;
            }
            let (fx, fy) = (self.xf.sx, self.xf.sy);
            let m = fx.min(fy);
            let mask = shadow_mask(
                self.dx(sx),
                self.dy(sy),
                sw * fx,
                shh * fy,
                r.map(|v| v * m),
                sh.blur * m,
                self.k,
            );
            // Shaffofsiz fon soyaning o'rtasini baribir yopadi — u yerni chizmaymiz.
            let covered =
                (s.bg.a >= 0.999 && opacity >= 0.999 && s.mask.is_none() && s.bg_clip_box == 0)
                    .then(|| {
                        let rm = s.radius.iter().copied().fold(0.0, f32::max) * self.km() + 1.0;
                        Clip {
                            x0: (self.dx(x) + rm).ceil() as i32,
                            y0: (self.dy(y) + rm).ceil() as i32,
                            x1: (self.dx(x + w) - rm).floor() as i32,
                            y1: (self.dy(y + h) - rm).floor() as i32,
                        }
                    })
                    .filter(|c| c.x0 < c.x1 && c.y0 < c.y1);
            self.canvas
                .fill_mask_except(&mask.0, (mask.1, mask.2), color, clip, covered);
        }
        // Ikonka (mask): fon rangi bilan SVG chiziladi, to'rtburchak emas.
        if let Some(img) = &s.mask {
            let (mw, mh) = s.mask_size.unwrap_or((w.min(h), w.min(h)));
            let (px_, py_) = s.mask_pos.unwrap_or((
                crate::style::Len::Val { px: 0.0, pct: 50.0 },
                crate::style::Len::Val { px: 0.0, pct: 50.0 },
            ));
            let ix = x + px_.or0(w - mw);
            let iy = y + py_.or0(h - mh);
            // `mask-repeat`: plitkalar quti ichida takrorlanadi.
            let span = |start: f32, step: f32, lo: f32, len: f32, on: bool| -> Vec<f32> {
                if !on || step < 0.5 {
                    return vec![start];
                }
                let mut a = start - ((start - lo) / step).ceil() * step;
                let mut v = Vec::new();
                while a < lo + len && v.len() < 400 {
                    v.push(a);
                    a += step;
                }
                v
            };
            let inner = clip.intersect(self.clip_of(x, y, w, h));
            for ty in span(iy, mh, y, h, s.mask_repeat & 2 != 0) {
                for tx in span(ix, mw, x, w, s.mask_repeat & 1 != 0) {
                    self.paint_image(img, tx, ty, mw, mh, Some(s.bg), opacity, inner);
                }
            }
        } else if s.bg_clip_text {
            // Fon matn ichida chiziladi (`text`).
        } else if let Some(g) = &s.gradient {
            let (cx, cy, cw, ch, cr) = bg_box(s, (x, y, w, h), s.bg_clip_box);
            let (gx, gy, gw, gh) = self.bg_origin_rect(s, (x, y, w, h));
            let mut p = Path::new();
            self.rrect(&mut p, cx, cy, cw, ch, cr, false);
            if s.bg_under {
                self.canvas.fill_path(&p, s.bg.with_alpha(opacity), clip);
            }
            // Pastki qatlamlar avval (oxirgisidan boshlab); `background-blend-mode` —
            // har qatlam ostidagilar bilan aralashadi.
            let all: Vec<&Rc<crate::style::Gradient>> = std::iter::once(g)
                .chain(s.bg_layers.iter().flat_map(|l| l.iter()))
                .collect();
            let area = clip
                .intersect(self.clip_of(cx, cy, cw, ch))
                .intersect(self.canvas.full());
            for (i, lg) in all.iter().enumerate().rev() {
                let mode = s.bg_blend.as_ref().map_or(0, |m| m[i % m.len()]);
                let under = i + 1 < all.len() || s.bg_under;
                let before =
                    (mode != 0 && under && !area.is_empty()).then(|| self.canvas.copy_rect(area));
                let shader = self.shader(lg, gx, gy, gw, gh);
                self.canvas.fill_path_shader(&p, shader, opacity, clip);
                if let Some(before) = before {
                    self.canvas.blend_mode(area, &before, mode);
                }
            }
        } else if s.bg.is_visible() {
            let (cx, cy, cw, ch, cr) = bg_box(s, (x, y, w, h), s.bg_clip_box);
            let mut p = Path::new();
            self.rrect(&mut p, cx, cy, cw, ch, cr, false);
            self.canvas.fill_path(&p, s.bg.with_alpha(opacity), clip);
        }
        if s.bg_image.is_some() {
            let (ox_, oy_, ow, oh) = self.bg_origin_rect(s, (x, y, w, h));
            let (cx, cy, cw, ch, _) = bg_box(s, (x, y, w, h), s.bg_clip_box);
            let bclip = if s.bg_clip_box != 0 || s.bg_fixed {
                clip.intersect(self.clip_of(cx, cy, cw, ch))
            } else {
                clip
            };
            if let Some(Image::Raster(r)) = &s.bg_image {
                self.paint_bg_raster(&r.0, s, ox_, oy_, ow, oh, bclip, opacity);
            } else if let Some(img) = &s.bg_image {
                let (iw, ih) = s.bg_size.unwrap_or((ow, oh));
                let ix = ox_ + s.bg_pos.0.or0(ow - iw);
                let iy = oy_ + s.bg_pos.1.or0(oh - ih);
                let mut inner = bclip;
                if s.radius.iter().any(|r| *r > 0.0) {
                    inner = bclip.intersect(self.clip_of(x, y, w, h));
                }
                self.paint_image(img, ix, iy, iw, ih, None, opacity, inner);
            }
        }
        // Chegara: tashqi va ichki yumaloq to'rtburchak orasi.
        let bw = s.border;
        let uniform = bw.iter().all(|v| (v - bw[0]).abs() < 0.01);
        if let Some(g) = s
            .border_image
            .as_ref()
            .filter(|_| bw.iter().any(|v| *v > 0.0))
        {
            // `border-image`: radiuslarsiz chegara halqasi gradient bilan.
            let mut p = Path::new();
            self.rrect(&mut p, x, y, w, h, [0.0; 4], false);
            self.rrect(
                &mut p,
                x + bw[3],
                y + bw[0],
                (w - bw[1] - bw[3]).max(0.0),
                (h - bw[0] - bw[2]).max(0.0),
                [0.0; 4],
                true,
            );
            let shader = self.shader(g, x, y, w, h);
            self.canvas.fill_path_shader(&p, shader, opacity, clip);
        } else if let Some(colors) = s.side_colors() {
            self.paint_border_sides(x, y, w, h, s, colors, clip, opacity);
        } else if s.border_style != 0 && uniform && bw[0] > 0.0 && s.border_color.is_visible() {
            self.paint_dashes(x, y, w, h, bw[0], s, clip, opacity);
        } else if bw.iter().any(|v| *v > 0.0) && s.border_color.is_visible() {
            let mut p = Path::new();
            self.rrect(&mut p, x, y, w, h, s.radius, false);
            // Ichki burchak: yumaloq — radius chegaraga kichrayadi; botiq
            // (notch, scoop) — o'zgarmaydi; bevel — 45° chiziq siljishi.
            let k = match s.corner_shape {
                2 | 3 => 0.0,
                1 => 2.0 - std::f32::consts::SQRT_2,
                _ => 1.0,
            };
            let inner_r = [
                (s.radius[0] - k * bw[3].max(bw[0])).max(0.0),
                (s.radius[1] - k * bw[1].max(bw[0])).max(0.0),
                (s.radius[2] - k * bw[1].max(bw[2])).max(0.0),
                (s.radius[3] - k * bw[3].max(bw[2])).max(0.0),
            ];
            self.rrect(
                &mut p,
                x + bw[3],
                y + bw[0],
                (w - bw[1] - bw[3]).max(0.0),
                (h - bw[0] - bw[2]).max(0.0),
                inner_r,
                true,
            );
            self.canvas
                .fill_path(&p, s.border_color.with_alpha(opacity), clip);
        }
        match &b.kind {
            Kind::Para { runs, lines } => {
                let para = self.paras;
                self.paras += 1;
                for (li, line) in lines.iter().enumerate() {
                    self.inline_backgrounds(runs, line, x, y, opacity, clip);
                    for f in line.frags.iter().filter(|f| !f.text.is_empty()) {
                        let rs = &runs[f.run].style;
                        self.record_frag(b.node, (para, li), f, line, (x, y), rs, clip, opacity);
                        self.text(
                            &f.text,
                            x + f.x,
                            y + line.y + line.baseline - rs.shift,
                            rs,
                            opacity,
                            clip,
                        );
                        if rs.deco != 0 {
                            let base = y + line.y + line.baseline - rs.shift;
                            self.decorate(rs, x + f.x, base, f.w, opacity, clip);
                        }
                        if let Some(e) = &rs.emphasis {
                            let base = y + line.y + line.baseline - rs.shift;
                            self.emphasize(rs, e, &f.text, x + f.x, base, opacity, clip);
                        }
                    }
                }
            }
            Kind::Control(c) => self.paint_control(b, c, x, y, clip, opacity),
            _ => {}
        }
        // `column-rule`: ustunlar orasidagi tik chiziqlar (kontent balandligida).
        if let Some((rw, rc)) = s.column_rule
            && (s.columns.0 > 1 || s.columns.1.is_some())
            && rc.is_visible()
        {
            let (l, t) = (
                s.border[3] + s.padding[3].or0(w),
                s.border[0] + s.padding[0].or0(w),
            );
            let cw = w - l - s.border[1] - s.padding[1].or0(w);
            let ch = (b.content_bottom - t).max(0.0);
            let (n, colw, gap) = crate::layout::column_geometry(s, cw);
            let whole = [(0.0, ch)];
            let bands = if b.col_bands.is_empty() {
                &whole[..]
            } else {
                &b.col_bands[..]
            };
            for &(by, bh) in bands {
                for i in 1..n {
                    let cx = x + l + i as f32 * (colw + gap) - gap / 2.0;
                    let mut p = Path::new();
                    self.rrect(&mut p, cx - rw / 2.0, y + t + by, rw, bh, [0.0; 4], false);
                    self.canvas.fill_path(&p, rc.with_alpha(opacity), clip);
                }
            }
        }
    }

    /// Inline elementlarning bosish maydonlari: har qatordagi ketma-ket bo'laklari
    /// (qator balandligida) — ichki element tashqisidan keyin, demak ustun.
    fn inline_hits(
        &mut self,
        runs: &[Run],
        lines: &[crate::layout::Line],
        x: f32,
        y: f32,
        clip: Clip,
    ) {
        for line in lines {
            let mut i = 0;
            while i < line.frags.len() {
                let r = &runs[line.frags[i].run];
                let Some(node) = r.node else {
                    i += 1;
                    continue;
                };
                let mut j = i;
                while j + 1 < line.frags.len() && runs[line.frags[j + 1].run].node == Some(node) {
                    j += 1;
                }
                let (a, z) = (&line.frags[i], &line.frags[j]);
                let cursor = match r.style.cursor {
                    Cursor::Auto => Cursor::Default,
                    c => c,
                };
                let (lx, ly) = (x + a.x, y + line.y);
                self.hits.push(Hit {
                    node,
                    cursor,
                    rect: Rect {
                        x: self.dx(lx) / self.k,
                        y: self.dy(ly) / self.k,
                        w: (z.x + z.w - a.x) * self.xf.sx,
                        h: line.h * self.xf.sy,
                    },
                    clip,
                    scroll: false,
                });
                i = j + 1;
            }
        }
    }

    /// Fonli inline elementlar: qatordagi ketma-ket bo'laklari ostiga bitta
    /// (padding bilan kengaytirilgan) yumaloq to'rtburchak.
    fn inline_backgrounds(
        &mut self,
        runs: &[Run],
        line: &crate::layout::Line,
        x: f32,
        y: f32,
        opacity: f32,
        clip: Clip,
    ) {
        let mut i = 0;
        while i < line.frags.len() {
            let Some(bs) = runs[line.frags[i].run].boxed.clone() else {
                i += 1;
                continue;
            };
            let mut j = i;
            while j + 1 < line.frags.len()
                && runs[line.frags[j + 1].run]
                    .boxed
                    .as_ref()
                    .is_some_and(|o| Rc::ptr_eq(o, &bs))
            {
                j += 1;
            }
            let (a, z) = (&line.frags[i], &line.frags[j]);
            let pad = bs.padding.map(|p| p.or0(0.0));
            let face = self.fonts.face(bs.face());
            let (asc, desc) = (face.ascender * bs.font_size, -face.descender * bs.font_size);
            let base = y + line.y + line.baseline - bs.shift;
            // Gorizontal padding — spacer bo'laklari ichida.
            // Inline quti qatorlarga bo'linsa: `slice` — burchaklar faqat boshi va
            // oxirida; `clone` — har bo'lak to'liq quti (padding va radius bilan).
            let same = |r: &Run| r.boxed.as_ref().is_some_and(|o| Rc::ptr_eq(o, &bs));
            let first = runs.iter().position(same);
            let last = runs.iter().rposition(same);
            let opens =
                first == Some(a.run) || runs[a.run].alt_of.is_some_and(|o| Some(o) == first);
            let closes = last == Some(z.run) || runs[z.run].alt_of.is_some_and(|o| Some(o) == last);
            let mut left = x + a.x;
            let mut w = z.x + z.w - a.x;
            let mut r = bs.radius;
            if bs.deco_clone {
                // Padding joyi layout'da ajratilgan (qator chetida).
                if !opens {
                    left -= pad[3];
                    w += pad[3];
                }
                if !closes {
                    w += pad[1];
                }
            } else {
                if !opens {
                    r[0] = 0.0;
                    r[3] = 0.0;
                }
                if !closes {
                    r[1] = 0.0;
                    r[2] = 0.0;
                }
            }
            let top = base - asc - pad[0];
            let h = asc + desc + pad[0] + pad[2];
            let mut p = Path::new();
            self.rrect(&mut p, left, top, w, h, r, false);
            self.canvas.fill_path(&p, bs.bg.with_alpha(opacity), clip);
            i = j + 1;
        }
    }

    /// `border-style: dashed / dotted` (bir xil qalinlikdagi ramka): o'rta chiziq bo'ylab
    /// teng bo'laklar — chiziqchalar (3w + 3w) yoki doiracha nuqtalar (har 2w da).
    #[allow(clippy::too_many_arguments)]
    fn paint_dashes(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        bw: f32,
        s: &Style,
        clip: Clip,
        opacity: f32,
    ) {
        let k = self.km();
        let half = bw / 2.0;
        let (x0, y0, x1, y1) = (x + half, y + half, x + w - half, y + h - half);
        let max_r = ((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
        let r = s.radius.map(|r| (r - half).clamp(0.0, max_r));
        // Perimetr (soat yo'nalishida, chap-yuqori burchak yoyidan keyin boshlanadi).
        let mut pts: Vec<Point> = Vec::new();
        let corner = |pts: &mut Vec<Point>, cx: f32, cy: f32, r: f32, a0: f32| {
            let n = if r > 0.0 { 8 } else { 0 };
            for i in 0..=n {
                let a = (a0 + 90.0 * i as f32 / n.max(1) as f32).to_radians();
                pts.push(point(self.dx(cx + r * a.cos()), self.dy(cy + r * a.sin())));
            }
        };
        corner(&mut pts, x1 - r[1], y0 + r[1], r[1], -90.0);
        corner(&mut pts, x1 - r[2], y1 - r[2], r[2], 0.0);
        corner(&mut pts, x0 + r[3], y1 - r[3], r[3], 90.0);
        corner(&mut pts, x0 + r[0], y0 + r[0], r[0], 180.0);
        pts.push(point(self.dx(x0 + r[0]), self.dy(y0)));
        pts.push(pts[0]);
        let seg: Vec<f32> = pts
            .windows(2)
            .map(|p| (p[1].x - p[0].x).hypot(p[1].y - p[0].y))
            .collect();
        let total: f32 = seg.iter().sum();
        if total <= 0.0 {
            return;
        }
        // Masofa bo'yicha perimetrdagi nuqta.
        let at = |d: f32| -> Point {
            let mut d = d.rem_euclid(total);
            for (i, l) in seg.iter().enumerate() {
                if d <= *l || i + 1 == seg.len() {
                    let t = if *l > 0.0 { d / l } else { 0.0 };
                    let (a, b) = (pts[i], pts[i + 1]);
                    return point(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                }
                d -= l;
            }
            pts[0]
        };
        let color = s.border_color.with_alpha(opacity);
        let wpx = bw * k;
        let mut path = Path::new();
        if s.border_style == 2 {
            let n = (total / (2.0 * wpx)).round().max(1.0) as usize;
            let step = total / n as f32;
            for i in 0..n {
                let c = at(i as f32 * step);
                path.circle(c.x, c.y, wpx / 2.0);
            }
        } else {
            let period = (6.0 * wpx).max(6.0 * k);
            let n = (total / period).round().max(1.0) as usize;
            let step = total / n as f32;
            let mut dashes = Vec::new();
            for i in 0..n {
                let (a, b) = (i as f32 * step, i as f32 * step + step / 2.0);
                // Yoy ustida ham egilsin: chiziqcha bir necha nuqtadan.
                dashes.push(
                    (0..=4)
                        .map(|j| at(a + (b - a) * j as f32 / 4.0))
                        .collect::<Vec<_>>(),
                );
            }
            path = stroke(&dashes, wpx);
        }
        self.canvas.fill_path(&path, color, clip);
    }

    /// Ro'yxat markeri: kontent chap chetidan tashqarida, birinchi qator tayanch chizig'ida.
    fn paint_marker(&mut self, b: &LBox, m: &str, x: f32, y: f32, clip: Clip, opacity: f32) {
        // Birinchi matn qatori (ichma-ich qutilar orqali).
        fn first_line(b: &LBox, oy: f32) -> Option<(f32, Rc<Style>)> {
            if let Kind::Para { lines, runs } = &b.kind {
                let l = lines.first()?;
                let run = l.frags.first().map_or(0, |f| f.run);
                return Some((oy + l.y + l.baseline, runs.get(run)?.style.clone()));
            }
            b.children
                .iter()
                .filter(|c| !c.style.out_of_flow())
                .find_map(|c| first_line(c, oy + c.y))
        }
        let s = &b.style;
        let left = x + s.border[3] + s.padding[3].or0(b.w);
        let (base, ts) = first_line(b, y).unwrap_or_else(|| {
            let f = self.fonts.face(s.face());
            (
                y + s.padding[0].or0(b.w) + f.ascender * s.font_size,
                b.style.clone(),
            )
        });
        // `list-style-image`: matn o'rniga rasm (birinchi qator o'rtasida).
        if let Some(img) = &s.list_image {
            let fs = ts.font_size;
            let (iw, ih) = match img {
                Image::Raster(r) => (r.0.w as f32, r.0.h as f32),
                _ => (fs * 0.6, fs * 0.6),
            };
            let (iw, ih) = if ih > fs * 1.2 {
                (iw * fs * 1.2 / ih, fs * 1.2)
            } else {
                (iw, ih)
            };
            let ix = left - iw - fs * 0.5;
            let iy = base - fs * 0.35 - ih / 2.0;
            self.paint_image(img, ix, iy, iw, ih, None, opacity, clip);
            return;
        }
        let ms = match &b.marker_style {
            Some(m) => {
                let mut ms = (**m).clone();
                ms.deco = 0;
                ms
            }
            None => {
                let mut ms = (*ts).clone();
                ms.color = s.color;
                ms.deco = 0;
                ms.italic = false;
                ms
            }
        };
        let w = self
            .fonts
            .measure(m, ms.font_size, ms.face(), ms.letter_spacing);
        // Brauzer: marker va matn orasida ~0.5em.
        // `content: "→ "` — oraliq matnning o'zida.
        let gap = if m.ends_with(char::is_whitespace) {
            0.0
        } else if m.ends_with('.') {
            0.3
        } else {
            0.55
        } * ms.font_size;
        self.text(m, left - gap - w, base, &ms, opacity, clip);
    }

    /// Brauzerdagidek checkbox (yumaloq burchakli kvadrat, belgi) yoki radio (doira, nuqta).
    /// CSS gradienti → piksel koordinatalaridagi bo'yoq (quti: `x, y, w, h` CSS px).
    fn shader(
        &self,
        g: &crate::style::Gradient,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) -> crate::raster::Shader {
        use crate::raster::{Shader, ShaderKind};
        use crate::style::GradKind;
        let (kx, ky) = (self.k * self.xf.sx, self.k * self.xf.sy);
        let (kind, len) = match &g.kind {
            &GradKind::Linear { angle, corner } => {
                // CSS burchagi: 0deg — yuqoriga, 90deg — o'ngga; burchakka — diagonalga tik.
                let angle = match corner {
                    Some((sx, sy)) => (sx * h).atan2(sy * w).to_degrees(),
                    None => angle,
                };
                let rad = angle.to_radians();
                let (dx, dy) = (rad.sin(), -rad.cos());
                let half = (w * dx.abs() + h * dy.abs()) / 2.0;
                let (cx, cy) = (x + w / 2.0, y + h / 2.0);
                let p0 = pt(self.dx(cx - dx * half), self.dy(cy - dy * half));
                let p1 = pt(self.dx(cx + dx * half), self.dy(cy + dy * half));
                (ShaderKind::Linear { p0, p1 }, 2.0 * half)
            }
            GradKind::Radial {
                circle,
                extent,
                size,
                pos,
            } => {
                let (cx, cy) = (pos.0.or0(w), pos.1.or0(h));
                let (sx, sy) = ((cx).max(w - cx), (cy).max(h - cy));
                let (nx, ny) = ((cx).min(w - cx), (cy).min(h - cy));
                let (rx, ry) = match size {
                    Some((a, b)) => {
                        let rx = a.or0(w);
                        (rx, if *circle { rx } else { b.or0(h) })
                    }
                    None => {
                        let (fx, fy) = match extent {
                            1 | 2 => (nx, ny),
                            _ => (sx, sy),
                        };
                        let corner = *extent == 0 || *extent == 2;
                        if *circle {
                            let r = if corner {
                                fx.hypot(fy)
                            } else if *extent == 1 {
                                fx.min(fy)
                            } else {
                                fx.max(fy)
                            };
                            (r, r)
                        } else if corner {
                            (fx * std::f32::consts::SQRT_2, fy * std::f32::consts::SQRT_2)
                        } else {
                            (fx, fy)
                        }
                    }
                };
                let c = pt(self.dx(x + cx), self.dy(y + cy));
                (
                    ShaderKind::Radial {
                        c,
                        rx: rx * kx,
                        ry: ry * ky,
                    },
                    rx,
                )
            }
            GradKind::Conic { from, pos } => {
                let c = pt(self.dx(x + pos.0.or0(w)), self.dy(y + pos.1.or0(h)));
                (
                    ShaderKind::Conic {
                        c,
                        from: from.to_radians(),
                    },
                    1.0,
                )
            }
        };
        Shader {
            kind,
            stops: g.positions(len),
            repeat: g.repeat,
        }
    }

    /// `<progress>`/`<meter>`: yumaloq trek va uning ichida to'lgan qism.
    #[allow(clippy::too_many_arguments)]
    fn paint_meter(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fill: Option<f32>,
        color: Option<Color>,
        s: &Style,
        clip: Clip,
        opacity: f32,
    ) {
        let r = [(h / 2.0).min(5.0); 4];
        let track = if s.bg.is_visible() {
            s.bg
        } else {
            Color::rgb(239, 239, 239)
        };
        let mut p = Path::new();
        self.rrect(&mut p, x, y, w, h, r, false);
        self.canvas.fill_path(&p, track.with_alpha(opacity), clip);
        let edge = Color::rgb(0, 0, 0).with_alpha(0.18 * opacity);
        let mut ring = Path::new();
        self.rrect(&mut ring, x, y, w, h, r, false);
        let inner = r.map(|v| (v - 1.0).max(0.0));
        self.rrect(&mut ring, x + 1.0, y + 1.0, w - 2.0, h - 2.0, inner, true);
        self.canvas.fill_path(&ring, edge, clip);
        let Some(fill) = fill else { return };
        let fw = (w * fill.clamp(0.0, 1.0)).round();
        if fw <= 0.0 {
            return;
        }
        let color = color.unwrap_or_else(|| s.accent_color());
        // To'lgan qism trek shaklida qirqiladi: chap tomoni yumaloq, o'ng tomoni — to'liq bo'lsa.
        let part = clip.intersect(self.clip_of(x, y, fw, h));
        let mut f = Path::new();
        self.rrect(&mut f, x, y, w, h, r, false);
        self.canvas.fill_path(&f, color.with_alpha(opacity), part);
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_check(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radio: bool,
        checked: bool,
        s: &Style,
        clip: Clip,
        opacity: f32,
    ) {
        let accent = s.accent_color().with_alpha(opacity);
        let white = Color::WHITE.with_alpha(opacity);
        let edge = Color::rgb(118, 118, 118).with_alpha(opacity);
        let k = self.km();
        let size = w.min(h);
        let (x, y) = (x + (w - size) / 2.0, y + (h - size) / 2.0);
        if radio {
            let (cx, cy, r) = (
                self.dx(x + size / 2.0),
                self.dy(y + size / 2.0),
                size / 2.0 * k,
            );
            let disc = |r: f32| {
                let mut p = Path::new();
                p.circle(cx, cy, r);
                p
            };
            self.canvas
                .fill_path(&disc(r), if checked { accent } else { edge }, clip);
            self.canvas.fill_path(&disc(r - k), white, clip);
            if checked {
                self.canvas.fill_path(&disc(r - 3.0 * k), accent, clip);
            }
            return;
        }
        let rr = [2.0; 4];
        let mut p = Path::new();
        self.rrect(&mut p, x, y, size, size, rr, false);
        if checked {
            self.canvas.fill_path(&p, accent, clip);
            let pt = |u: f32, v: f32| point(self.dx(x + u * size), self.dy(y + v * size));
            let tick = vec![vec![pt(0.22, 0.52), pt(0.42, 0.72), pt(0.78, 0.3)]];
            let path = stroke(&tick, size * 0.16 * k);
            self.canvas.fill_path(&path, white, clip);
        } else {
            self.canvas.fill_path(&p, edge, clip);
            let mut inner = Path::new();
            self.rrect(
                &mut inner,
                x + 1.0,
                y + 1.0,
                size - 2.0,
                size - 2.0,
                [1.0; 4],
                false,
            );
            self.canvas.fill_path(&inner, white, clip);
        }
    }

    /// Fon joylashuvi qutisi: `background-attachment: fixed` — ko'rinish oynasi,
    /// aks holda `background-origin`.
    fn bg_origin_rect(&self, s: &Style, r: (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
        if s.bg_fixed {
            let v = self.view;
            return (v.x, v.y, v.w, v.h);
        }
        let (x, y, w, h, _) = bg_box(s, r, s.bg_origin);
        (x, y, w, h)
    }

    /// `text-emphasis`: har bir ko'rinadigan belgi ustida (yoki ostida) kichik belgi.
    #[allow(clippy::too_many_arguments)]
    fn emphasize(
        &mut self,
        rs: &Style,
        (mark, color, under): &(String, Option<Color>, bool),
        text: &str,
        x: f32,
        base: f32,
        opacity: f32,
        clip: Clip,
    ) {
        let fs = rs.font_size;
        let ms = Style {
            font_size: fs * 0.5,
            color: color.unwrap_or(rs.color),
            text_fill: None,
            deco: 0,
            text_stroke: (0.0, None),
            text_shadow: None,
            emphasis: None,
            letter_spacing: 0.0,
            ..rs.clone()
        };
        let mw = self.fonts.measure(mark, ms.font_size, ms.face(), 0.0);
        let y = if *under {
            base + fs * 0.25 + ms.font_size * 0.8
        } else {
            base - fs * 0.85
        };
        for (i, ch) in text.char_indices() {
            if ch.is_whitespace() || ch.is_ascii_punctuation() {
                continue;
            }
            let pre = self
                .fonts
                .measure(&text[..i], fs, rs.face(), rs.letter_spacing);
            let cw = self
                .fonts
                .measure(&text[i..i + ch.len_utf8()], fs, rs.face(), 0.0);
            self.text(mark, x + pre + (cw - mw) / 2.0, y, &ms, opacity, clip);
        }
    }

    /// `text-decoration` chiziqlari (ostidan, ustidan, o'rtasidan).
    fn decorate(&mut self, rs: &Style, x: f32, base: f32, w: f32, opacity: f32, clip: Clip) {
        let fs = rs.font_size;
        let t = if rs.deco_thick > 0.0 {
            rs.deco_thick
        } else {
            (fs / 14.0).max(1.0)
        };
        let color = rs.deco_color.unwrap_or(rs.color).with_alpha(opacity);
        let lines = [
            (
                crate::style::UNDERLINE,
                base + rs.deco_offset.unwrap_or(if rs.underline_under {
                    fs * 0.25
                } else {
                    fs * 0.1
                }) + t / 2.0,
            ),
            (crate::style::OVERLINE, base - fs * 0.85),
            (crate::style::LINE_THROUGH, base - fs * 0.3),
        ];
        for (bit, ly) in lines {
            if rs.deco & bit == 0 {
                continue;
            }
            let mut p = Path::new();
            match rs.deco_style {
                // double: ikki ingichka chiziq.
                1 => {
                    let th = (t * 0.75).max(1.0);
                    self.rrect(&mut p, x, ly - th * 1.5, w, th, [0.0; 4], false);
                    self.rrect(&mut p, x, ly + th * 0.5, w, th, [0.0; 4], false);
                }
                // dotted / dashed: nuqtalar (t) yoki chiziqchalar (3t), oralig'i bilan.
                2 | 3 => {
                    let (len, gap) = if rs.deco_style == 2 {
                        (t, t)
                    } else {
                        (3.0 * t, 2.0 * t)
                    };
                    let mut cx = x;
                    while cx < x + w {
                        let seg = len.min(x + w - cx);
                        let r = if rs.deco_style == 2 { t / 2.0 } else { 0.0 };
                        self.rrect(&mut p, cx, ly - t / 2.0, seg, t, [r; 4], false);
                        cx += len + gap;
                    }
                }
                // wavy: sinusoida bo'ylab qalinlikdagi lenta.
                4 => {
                    let amp = t * 1.2;
                    let period = t * 6.0;
                    let n = ((w / (period / 8.0)).ceil() as usize).max(2);
                    let wave = |i: usize| {
                        let px = x + w * i as f32 / n as f32;
                        let py = ly + amp * ((px - x) / period * std::f32::consts::TAU).sin();
                        (px, py)
                    };
                    for i in 0..=n {
                        let (px, py) = wave(i);
                        let q = pt(self.dx(px), self.dy(py - t / 2.0));
                        if i == 0 {
                            p.move_to(q);
                        } else {
                            p.line_to(q);
                        }
                    }
                    for i in (0..=n).rev() {
                        let (px, py) = wave(i);
                        p.line_to(pt(self.dx(px), self.dy(py + t / 2.0)));
                    }
                    p.close();
                }
                _ => self.rrect(&mut p, x, ly - t / 2.0, w, t, [0.0; 4], false),
            }
            self.canvas.fill_path(&p, color, clip);
        }
    }

    /// Matn bo'lagini yozib qo'yadi va (belgilangan bo'lsa) fonini chizadi.
    #[allow(clippy::too_many_arguments)]
    fn record_frag(
        &mut self,
        node: Option<NodeId>,
        (para, line_no): (usize, usize),
        f: &crate::layout::Frag,
        line: &crate::layout::Line,
        (x, y): (f32, f32),
        rs: &Style,
        clip: Clip,
        opacity: f32,
    ) {
        let i = self.frags.len();
        let stops = self
            .fonts
            .stops(&f.text, rs.font_size, rs.face(), rs.letter_spacing);
        let n = stops.len() - 1;
        if let Some(((a, ao), (z, zo), bg)) = self.doc_sel
            && (a..=z).contains(&i)
        {
            let from = if i == a { ao.min(n) } else { 0 };
            let to = if i == z { zo.min(n) } else { n };
            if to > from {
                let (p, q) = (stops[from], stops[to]);
                let mut path = Path::new();
                self.rrect(
                    &mut path,
                    x + f.x + p.min(q),
                    y + line.y,
                    (q - p).abs(),
                    line.h,
                    [0.0; 4],
                    false,
                );
                self.canvas.fill_path(&path, bg.with_alpha(opacity), clip);
            }
        }
        let (sx, sy) = (self.xf.sx, self.xf.sy);
        let (px, py) = (self.dx(x + f.x), self.dy(y + line.y));
        let (pw, ph) = (f.w * self.k * sx, line.h * self.k * sy);
        let visible = px < clip.x1 as f32
            && px + pw > clip.x0 as f32
            && py < clip.y1 as f32
            && py + ph > clip.y0 as f32;
        self.frags.push(TextFrag {
            node,
            para,
            line: line_no,
            text: f.text.clone(),
            x: px / self.k,
            y: py / self.k,
            w: f.w * sx,
            h: line.h * sy,
            stops: stops.into_iter().map(|v| v * sx).collect(),
            visible,
            selectable: !matches!(rs.cursor, Cursor::Pointer) && !rs.no_select,
        });
    }

    /// Rasm: `object-fit` bo'yicha joylab, qutiga (va yumaloq burchaklarga) kesib.
    /// Fon rasmi: o'lcham (`cover`/`contain`/aniq/tabiiy), joy va takrorlash; quti ichida kesiladi.
    #[allow(clippy::too_many_arguments)]
    fn paint_bg_raster(
        &mut self,
        img: &Rc<crate::png::Image>,
        s: &Style,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        clip: Clip,
        opacity: f32,
    ) {
        let (nw, nh) = (img.w as f32, img.h as f32);
        if nw <= 0.0 || nh <= 0.0 || w <= 0.0 || h <= 0.0 {
            return;
        }
        let (iw, ih) = match (s.bg_fit, s.bg_size) {
            (1, _) => {
                let k = (w / nw).max(h / nh);
                (nw * k, nh * k)
            }
            (2, _) => {
                let k = (w / nw).min(h / nh);
                (nw * k, nh * k)
            }
            (_, Some((sw, sh))) => (sw, sh),
            _ => (nw, nh),
        };
        if iw < 0.5 || ih < 0.5 {
            return;
        }
        let x0 = x + s.bg_pos.0.or0(w - iw);
        let y0 = y + s.bg_pos.1.or0(h - ih);
        // Takrorlanganda — quti chap/yuqori chetigacha orqaga.
        let xs: Vec<f32> = if s.bg_repeat & 1 != 0 {
            let start = x0 - ((x0 - x) / iw).ceil() * iw;
            (0..)
                .map(|i| start + i as f32 * iw)
                .take_while(|v| *v < x + w)
                .collect()
        } else {
            vec![x0]
        };
        let ys: Vec<f32> = if s.bg_repeat & 2 != 0 {
            let start = y0 - ((y0 - y) / ih).ceil() * ih;
            (0..)
                .map(|i| start + i as f32 * ih)
                .take_while(|v| *v < y + h)
                .collect()
        } else {
            vec![y0]
        };
        let inner = clip.intersect(self.clip_of(x, y, w, h));
        let saved = self.canvas.clip_mask.clone();
        if s.radius.iter().any(|r| *r > 0.0) {
            let mut p = Path::new();
            self.rrect(&mut p, x, y, w, h, s.radius, false);
            if let Some(m) = crate::raster::rasterize(&p, inner) {
                let m = match &saved {
                    Some(o) => m.intersect(o),
                    None => m,
                };
                self.canvas.clip_mask = Some(Rc::new(m));
            }
        }
        for &ty in &ys {
            for &tx in &xs {
                let (px0, py0) = (self.dx(tx).round(), self.dy(ty).round());
                let (px1, py1) = (self.dx(tx + iw).round(), self.dy(ty + ih).round());
                let (bw, bh) = ((px1 - px0).max(1.0) as usize, (py1 - py0).max(1.0) as usize);
                let bitmap = crate::img::scaled(img, bw, bh, s.pixelated);
                self.canvas
                    .draw_bitmap(&bitmap, px0 as i32, py0 as i32, opacity, inner);
            }
        }
        self.canvas.clip_mask = saved;
    }

    fn paint_img(
        &mut self,
        b: &LBox,
        img: &Rc<crate::png::Image>,
        (cx, cy, cw, ch): (f32, f32, f32, f32),
        clip: Clip,
        opacity: f32,
    ) {
        use crate::style::Fit;
        let s = &b.style;
        let (nw, nh) = (img.w as f32, img.h as f32);
        if nw <= 0.0 || nh <= 0.0 || cw <= 0.0 || ch <= 0.0 {
            return;
        }
        let (fit_w, fit_h) = (cw / nw, ch / nh);
        let (dw, dh) = match s.object_fit {
            Fit::Fill => (cw, ch),
            Fit::Contain => (nw * fit_w.min(fit_h), nh * fit_w.min(fit_h)),
            Fit::Cover => (nw * fit_w.max(fit_h), nh * fit_w.max(fit_h)),
            Fit::None => (nw, nh),
            Fit::ScaleDown => {
                let r = fit_w.min(fit_h).min(1.0);
                (nw * r, nh * r)
            }
        };
        let (ix, iy) = (
            cx + s.object_pos.0.or0(cw - dw),
            cy + s.object_pos.1.or0(ch - dh),
        );
        let (px0, py0) = (self.dx(ix).round(), self.dy(iy).round());
        let (px1, py1) = (self.dx(ix + dw).round(), self.dy(iy + dh).round());
        let (bw, bh) = ((px1 - px0).max(1.0) as usize, (py1 - py0).max(1.0) as usize);
        let bitmap = crate::img::scaled(img, bw, bh, s.pixelated);
        let inner = clip.intersect(self.clip_of(cx, cy, cw, ch));
        // Yumaloq burchaklar: rasm ham burchakdan chiqmaydi.
        let saved = self.canvas.clip_mask.clone();
        if s.radius.iter().any(|r| *r > 0.0) {
            let bwd = s.border;
            let r = s.radius.map(|r| (r - bwd[0].max(bwd[3])).max(0.0));
            let mut p = Path::new();
            self.rrect(&mut p, cx, cy, cw, ch, r, false);
            if let Some(m) = crate::raster::rasterize(&p, inner) {
                let m = match &saved {
                    Some(outer) => m.intersect(outer),
                    None => m,
                };
                self.canvas.clip_mask = Some(Rc::new(m));
            }
        }
        self.canvas
            .draw_bitmap(&bitmap, px0 as i32, py0 as i32, opacity, inner);
        self.canvas.clip_mask = saved;
    }

    fn paint_control(&mut self, b: &LBox, c: &Control, x: f32, y: f32, clip: Clip, opacity: f32) {
        let s = &b.style;
        let p = s.padding.map(|v| v.or0(b.w));
        let bw = s.border;
        let cx = x + p[3] + bw[3];
        let cy = y + p[0] + bw[0];
        let cw = b.w - p[1] - p[3] - bw[1] - bw[3];
        let ch = b.h - p[0] - p[2] - bw[0] - bw[2];
        let inner = clip.intersect(self.clip_of(cx, y, cw.max(0.0), b.h));
        let f = self.fonts.face(s.face());
        let asc = f.ascender * s.font_size;
        let desc = -f.descender * s.font_size;
        let baseline = cy + (ch - (asc + desc)) / 2.0 + asc;
        let mut selection = None;
        if let Control::Text { rows: 1.., .. } = c {
            self.paint_multiline(b, c, (cx, cy, cw, ch), inner, clip, opacity);
            if s.resize_y
                && let Some(node) = b.node
            {
                // O'ng past burchakda ikki qiya chiziq (brauzerdagi tutqich).
                let (ex, ey) = (x + b.w - bw[1] - 3.0, y + b.h - bw[2] - 3.0);
                let lines: Vec<Vec<Point>> = [9.0, 5.0]
                    .iter()
                    .map(|d| {
                        vec![
                            point(self.dx(ex - d), self.dy(ey)),
                            point(self.dx(ex), self.dy(ey - d)),
                        ]
                    })
                    .collect();
                let color = match c {
                    Control::Text {
                        placeholder_color, ..
                    } => *placeholder_color,
                    _ => s.color,
                };
                let path = stroke(&lines, 1.2 * self.km());
                self.canvas
                    .fill_path(&path, color.with_alpha(opacity * 0.8), clip);
                let extra = if s.box_sizing_border {
                    0.0
                } else {
                    p[0] + p[2] + bw[0] + bw[2]
                };
                self.grips.push((node, extra));
            }
            return;
        }
        let blink_off = matches!(
            c,
            Control::Text {
                blink_off: true,
                ..
            }
        );
        let (text, color, caret) = match c {
            Control::Text {
                value,
                placeholder,
                placeholder_color,
                caret,
                selection: sel,
                ..
            } => {
                if value.is_empty() {
                    (placeholder.clone(), *placeholder_color, caret.map(|_| 0))
                } else {
                    selection = *sel;
                    (value.clone(), s.color, *caret)
                }
            }
            Control::Select(label) => (label.clone(), s.color, None),
            Control::Range { fill, track, thumb } => {
                self.paint_range(b, (x, y), *fill, track, thumb, clip, opacity);
                return;
            }
            Control::Plain | Control::Img(None) => return,
            &Control::Meter { fill, color } => {
                self.paint_meter(x, y, b.w, b.h, fill, color, s, clip, opacity);
                return;
            }
            &Control::Check { radio, checked } => {
                self.paint_check(cx, cy, cw, ch, radio, checked, s, clip, opacity);
                return;
            }
            Control::Img(Some(img)) => {
                self.paint_img(b, img, (cx, cy, cw.max(0.0), ch.max(0.0)), clip, opacity);
                return;
            }
        };
        let (shift, caret_px) = self.record_stops(b, x, y);
        let caret_px = caret.and(caret_px).or(caret.map(|_| 0.0));
        if let (Some((from, to, bg)), Some((_, stops, _))) = (selection, self.text_stops.last()) {
            // O'ngdan chapga matnda to'xtash joylari kamaymasligi mumkin.
            let (p, q) = (
                stops[from.min(stops.len() - 1)].0,
                stops[to.min(stops.len() - 1)].0,
            );
            let (a, z) = (p.min(q), p.max(q));
            let mut path = Path::new();
            self.rrect(
                &mut path,
                a,
                baseline - asc * 1.05,
                z - a,
                (asc + desc) * 1.1,
                [0.0; 4],
                false,
            );
            self.canvas.fill_path(&path, bg.with_alpha(opacity), inner);
        }
        self.text(
            &text,
            cx - shift,
            baseline,
            &Style {
                color,
                ..s.as_ref().clone()
            },
            opacity,
            inner,
        );
        if let Some(px) = caret_px.filter(|_| !blink_off) {
            let caret_x = cx - shift + px;
            let mut path = Path::new();
            self.rrect(
                &mut path,
                caret_x,
                baseline - asc * 0.95,
                1.5,
                (asc + desc) * 0.95,
                [0.0; 4],
                false,
            );
            self.canvas
                .fill_path(&path, s.caret.unwrap_or(s.color).with_alpha(opacity), clip);
        }
    }

    /// Slayder: trek (to'lgan qismi — gradientning birinchi rangi) va tutqich.
    #[allow(clippy::too_many_arguments)]
    fn paint_range(
        &mut self,
        b: &LBox,
        (x, y): (f32, f32),
        fill: f32,
        track: &Style,
        thumb: &Style,
        clip: Clip,
        opacity: f32,
    ) {
        let s = &b.style;
        let p = s.padding.map(|v| v.or0(b.w));
        let (cx, cw) = (
            x + p[3] + s.border[3],
            b.w - p[1] - p[3] - s.border[1] - s.border[3],
        );
        let mid = y + b.h / 2.0;
        let tw = thumb.width.resolve(cw).unwrap_or(16.0);
        let th = thumb.height.resolve(b.h).unwrap_or(tw);
        let track_h = track.height.resolve(b.h).unwrap_or(4.0);
        let (done, rest) = match &track.gradient {
            Some(g) => g.ends(),
            None => (track.bg, track.bg),
        };
        // Tutqich markazi trek bo'ylab: chetlarda tutqichning yarmi qoladi.
        let (x0, span) = (cx + tw / 2.0, (cw - tw).max(0.0));
        let at = x0 + span * fill;
        if let Some(node) = b.node {
            self.ranges.push((node, x0, span));
        }
        let r = track.radius;
        let ty = mid - track_h / 2.0;
        let mut p = Path::new();
        self.rrect(&mut p, cx, ty, cw, track_h, r, false);
        self.canvas.fill_path(&p, rest.with_alpha(opacity), clip);
        if at > cx {
            let saved = self.canvas.clip_mask.take();
            let mut p = Path::new();
            self.rrect(&mut p, cx, ty, cw, track_h, r, false);
            let part = clip.intersect(self.clip_of(cx, ty - 1.0, at - cx, track_h + 2.0));
            self.canvas.fill_path(&p, done.with_alpha(opacity), part);
            self.canvas.clip_mask = saved;
        }
        // Tutqich: soyalar (masalan, hover halqasi) va o'zi.
        let (tx, tyy) = (at - tw / 2.0, mid - th / 2.0);
        let radius = thumb.radius.map(|v| v.min(tw.min(th) / 2.0));
        for sh in thumb.shadows.iter().rev().filter(|sh| !sh.inset) {
            let g = sh.spread;
            if g <= 0.0 && sh.blur <= 0.0 {
                continue;
            }
            let mut p = Path::new();
            self.rrect(
                &mut p,
                tx + sh.x - g,
                tyy + sh.y - g,
                tw + 2.0 * g,
                th + 2.0 * g,
                radius.map(|v| v + g),
                false,
            );
            self.canvas
                .fill_path(&p, sh.color.with_alpha(opacity), clip);
        }
        let mut p = Path::new();
        self.rrect(&mut p, tx, tyy, tw, th, radius, false);
        self.canvas
            .fill_path(&p, thumb.bg.with_alpha(opacity), clip);
        if thumb.border[0] > 0.0 {
            let bw = thumb.border[0];
            let mut p = Path::new();
            self.rrect(&mut p, tx, tyy, tw, th, radius, false);
            self.rrect(
                &mut p,
                tx + bw,
                tyy + bw,
                tw - 2.0 * bw,
                th - 2.0 * bw,
                radius.map(|v| (v - bw).max(0.0)),
                true,
            );
            self.canvas
                .fill_path(&p, thumb.border_color.with_alpha(opacity), clip);
        }
    }

    /// Matn maydoni: har bir belgi chegarasining x o'rni (kursor va bosish uchun)
    /// yoziladi. Qaytaradi: matn siljishi (kursor ko'rinsin) va kursor x i.
    fn record_stops(&mut self, b: &LBox, x: f32, y: f32) -> (f32, Option<f32>) {
        let Kind::Control(Control::Text { value, caret, .. }) = &b.kind else {
            return (0.0, None);
        };
        let s = &b.style;
        let p = s.padding.map(|v| v.or0(b.w));
        let bw = s.border;
        let cx = x + p[3] + bw[3];
        let cy = y + p[0] + bw[0];
        let ch = b.h - p[0] - p[2] - bw[0] - bw[2];
        let cw = b.w - p[1] - p[3] - bw[1] - bw[3];
        let stops = self
            .fonts
            .stops(value, s.font_size, s.face(), s.letter_spacing);
        let caret_px = caret.map(|i| stops[i.min(stops.len() - 1)]);
        // Kursor ko'rinib tursin: kerak bo'lsa matn chapga suriladi.
        let shift = match caret_px {
            Some(px) if px > cw - 2.0 => px - cw + 2.0,
            _ => {
                // Sig'adigan matn `text-align` / `direction` bo'yicha joylanadi
                // (bo'sh maydonda — o'rinbosar matn kengligi bo'yicha).
                let width = match (value.is_empty(), &b.kind) {
                    (true, Kind::Control(Control::Text { placeholder, .. })) => {
                        self.fonts
                            .measure(placeholder, s.font_size, s.face(), s.letter_spacing)
                    }
                    _ => stops.iter().copied().fold(0.0, f32::max),
                };
                let free = (cw - width - 2.0).max(0.0);
                match s.text_align_x() {
                    crate::style::Align::Center => -free / 2.0,
                    crate::style::Align::End => -free,
                    _ => 0.0,
                }
            }
        };
        if let Some(node) = b.node {
            let at = stops.iter().map(|&s| (cx - shift + s, cy)).collect();
            self.text_stops.push((node, at, ch));
        }
        (shift, caret_px)
    }

    /// Ko'p qatorli matnni qatorlarga bo'ladi: `\n` va so'z chegaralarida (kenglik
    /// `cw`). Qaytaradi: qatorlar (birinchi belgi, oxiri, y) va har bir belgi
    /// chegarasining (x, y) o'rni — matn boshiga nisbatan.
    #[allow(clippy::type_complexity)]
    fn wrap_lines(
        &self,
        value: &str,
        cw: f32,
        lh: f32,
        s: &Style,
    ) -> (Vec<(usize, usize, f32)>, Vec<(f32, f32)>) {
        let chars: Vec<char> = value.chars().collect();
        let n = chars.len();
        let mut pos = vec![(0.0, 0.0); n + 1];
        let mut lines = Vec::new();
        let mut y = 0.0;
        let mut ps = 0;
        loop {
            let pe = (ps..n).find(|&i| chars[i] == '\n').unwrap_or(n);
            let para: String = chars[ps..pe].iter().collect();
            let st = self
                .fonts
                .stops(&para, s.font_size, s.face(), s.letter_spacing);
            let m = pe - ps;
            let mut a = 0;
            loop {
                let mut e = m;
                let mut brk = None;
                for i in a..m {
                    let ws = chars[ps + i].is_whitespace();
                    // Qator oxiridagi bo'shliqlar "osilib" turadi.
                    if !ws && i > a && st[i + 1] - st[a] > cw {
                        e = brk.filter(|&k| k > a).unwrap_or(i);
                        break;
                    }
                    if ws {
                        brk = Some(i + 1);
                    }
                }
                lines.push((ps + a, ps + e, y));
                // Qator oxiridagi chegara keyingi qatorning boshi (oxirgisidan tashqari).
                let last = if e == m { e } else { e - 1 };
                for k in a..=last {
                    pos[ps + k] = (st[k] - st[a], y);
                }
                y += lh;
                a = e;
                if a >= m {
                    break;
                }
            }
            if pe >= n {
                break;
            }
            ps = pe + 1;
        }
        (lines, pos)
    }

    /// `<textarea>`: qatorlarga o'ralgan matn, belgilash, kursor; kursor ko'rinib
    /// turishi uchun matn yuqoriga suriladi.
    fn paint_multiline(
        &mut self,
        b: &LBox,
        c: &Control,
        (cx, cy, cw, ch): (f32, f32, f32, f32),
        inner: Clip,
        clip: Clip,
        opacity: f32,
    ) {
        let Control::Text {
            value,
            placeholder,
            placeholder_color,
            caret,
            selection,
            blink_off,
            ..
        } = c
        else {
            return;
        };
        let s = b.style.clone();
        let f = self.fonts.face(s.face());
        let asc = f.ascender * s.font_size;
        let desc = -f.descender * s.font_size;
        let lh = s.line_height.max(asc + desc);
        let lead = (lh - (asc + desc)) / 2.0;
        let (lines, pos) = self.wrap_lines(value, cw.max(1.0), lh, &s);
        let caret_at = caret.map(|c| pos[c.min(pos.len() - 1)]);
        // Siljish: saqlangani (g'ildirak), kursor siljigan bo'lsa — u ko'rinadigan qilib.
        let content = lines.last().map_or(lh, |l| l.2 + lh);
        let max = (content - ch).max(0.0);
        let mut scroll = b
            .node
            .and_then(|n| self.scroll.get(&n))
            .copied()
            .unwrap_or(0.0);
        if let Some((_, y)) = caret_at
            && b.node.is_some()
            && b.node == self.follow
        {
            scroll = scroll.min(y).max(y + lh - ch);
        }
        let scroll = scroll.clamp(0.0, max);
        if let Some(node) = b.node {
            self.text_scroll.push((node, scroll, content, ch));
        }
        let top = cy - scroll;
        let inner = inner.intersect(self.clip_of(cx - 2.0, cy, cw + 4.0, ch.max(0.0)));
        if value.is_empty() {
            let st = Style {
                color: *placeholder_color,
                ..s.as_ref().clone()
            };
            self.text(placeholder, cx, top + lead + asc, &st, opacity, inner);
        } else {
            let chars: Vec<char> = value.chars().collect();
            if let Some((from, to, bg)) = *selection {
                for &(a, e, ly) in &lines {
                    let (p, q) = (from.max(a), to.min(e));
                    if p > q || (p == q && !(to > e && from <= e)) {
                        continue;
                    }
                    let (x0, x1) = (pos[p].0.min(pos[q.max(p)].0), pos[p].0.max(pos[q].0));
                    // Qator oxiridagi `\n` ham belgilangan bo'lsa — kichik qo'shimcha.
                    let tail = if to > e && e < chars.len() && chars[e] == '\n' {
                        s.font_size * 0.3
                    } else {
                        0.0
                    };
                    let mut path = Path::new();
                    self.rrect(
                        &mut path,
                        cx + x0,
                        top + ly,
                        x1 - x0 + tail,
                        lh,
                        [0.0; 4],
                        false,
                    );
                    self.canvas.fill_path(&path, bg.with_alpha(opacity), inner);
                }
            }
            for &(a, e, ly) in &lines {
                let text: String = chars[a..e].iter().filter(|c| **c != '\n').collect();
                if !text.is_empty() {
                    self.text(&text, cx, top + ly + lead + asc, &s, opacity, inner);
                }
            }
        }
        if let Some((px, py)) = caret_at.filter(|_| !blink_off) {
            let mut path = Path::new();
            self.rrect(
                &mut path,
                cx + px,
                top + py + lead + asc * 0.05,
                1.5,
                (asc + desc) * 0.95,
                [0.0; 4],
                false,
            );
            self.canvas.fill_path(
                &path,
                s.caret.unwrap_or(s.color).with_alpha(opacity),
                clip.intersect(inner),
            );
        }
        if let Some(node) = b.node {
            let at = pos.iter().map(|&(x, y)| (cx + x, top + y)).collect();
            self.text_stops.push((node, at, lh));
        }
    }

    #[allow(clippy::too_many_arguments)]
    /// `tint` — ikonka (mask) rangi; `None` bo'lsa SVG'ning o'z ranglari.
    fn paint_image(
        &mut self,
        img: &Image,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        tint: Option<Color>,
        opacity: f32,
        clip: Clip,
    ) {
        let k = self.km();
        match img {
            Image::Raster(r) => {
                let (px0, py0) = (self.dx(x).round(), self.dy(y).round());
                let (px1, py1) = (self.dx(x + w).round(), self.dy(y + h).round());
                let (bw, bh) = ((px1 - px0).max(1.0) as usize, (py1 - py0).max(1.0) as usize);
                let bitmap = crate::img::scaled(&r.0, bw, bh, false);
                self.canvas
                    .draw_bitmap(&bitmap, px0 as i32, py0 as i32, opacity, clip);
            }
            Image::Dot { color: dot, r } => {
                let mut p = Path::new();
                p.circle(self.dx(x + w / 2.0), self.dy(y + h / 2.0), r * k);
                self.canvas
                    .fill_path(&p, tint.unwrap_or(*dot).with_alpha(opacity), clip);
            }
            Image::Svg {
                path,
                view,
                stroke: st,
                fill,
            } => {
                let scale = w.min(h) / view * k;
                // Masshtab bir xil bo'lmasa — markazda kichik masshtab bilan.
                let (ox, oy) = (
                    self.dx(x + w / 2.0) - w / 2.0 * k,
                    self.dy(y + h / 2.0) - h / 2.0 * k,
                );
                let parts = svg::parse(path, scale, ox, oy);
                if let Some(fill) = fill {
                    let mut p = Path::new();
                    for (pts, _) in &parts {
                        p.contours.push(pts.clone());
                    }
                    self.canvas
                        .fill_path(&p, tint.unwrap_or(*fill).with_alpha(opacity), clip);
                }
                if let Some((sc, sw)) = st {
                    let lines: Vec<Vec<Point>> = parts
                        .iter()
                        .map(|(pts, closed)| {
                            let mut v = pts.clone();
                            if *closed && let Some(first) = pts.first() {
                                v.push(*first);
                            }
                            v
                        })
                        .collect();
                    let p = stroke(&lines, sw * scale);
                    self.canvas
                        .fill_path(&p, tint.unwrap_or(*sc).with_alpha(opacity), clip);
                }
            }
        }
    }

    fn text(&mut self, text: &str, x: f32, baseline: f32, s: &Style, opacity: f32, clip: Clip) {
        let k = self.km();
        let size = s.font_size * k;
        let bold = s.face();
        let color = s.text_fill.unwrap_or(s.color).with_alpha(opacity);
        let by = self.dy(baseline).round() as i32;
        if let Some(paint) = self.text_paint.clone()
            && let Some(m) = self.fonts.text_mask(
                text,
                self.dx(x),
                by,
                size,
                (bold, s.italic),
                s.letter_spacing * k,
            )
        {
            match paint {
                TextPaint::Shader(g) => self.canvas.fill_mask_shader(&m, g, opacity, clip),
                TextPaint::Color(c) => {
                    self.canvas
                        .fill_mask_at(&m, 0, 0, c.with_alpha(opacity), clip)
                }
            }
        }
        if !color.is_visible() && s.text_stroke.0 <= 0.0 {
            return;
        }
        if let Some(sh) = s.text_shadow.filter(|sh| sh.color.a > 0.0) {
            let shade = sh.color.with_alpha(opacity);
            let (sx, sy) = (self.dx(x) + sh.x * k, by + (sh.y * k).round() as i32);
            if sh.blur * k < 0.75 {
                self.fonts.draw(
                    self.canvas,
                    text,
                    sx,
                    sy,
                    size,
                    (bold, s.italic),
                    s.letter_spacing * k,
                    shade,
                    clip,
                );
            } else if let Some(m) =
                self.fonts
                    .text_mask(text, sx, sy, size, (bold, s.italic), s.letter_spacing * k)
            {
                // CSS: blur radiusi = 2σ.
                let m = crate::raster::blur(&m, sh.blur / 2.0 * k);
                self.canvas.fill_mask_at(&m, 0, 0, shade, clip);
            }
        }
        self.fonts.draw(
            self.canvas,
            text,
            self.dx(x),
            by,
            size,
            (bold, s.italic),
            s.letter_spacing * k,
            color,
            clip,
        );
        // `-webkit-text-stroke`: harf chegaralari bo'ylab chiziq.
        if s.text_stroke.0 > 0.0
            && let Some(m) = self.fonts.text_mask(
                text,
                self.dx(x),
                by,
                size,
                (bold, s.italic),
                s.letter_spacing * k,
            )
        {
            let ink = s.text_stroke.1.unwrap_or(s.color).with_alpha(opacity);
            let ring = crate::raster::outline(&m, s.text_stroke.0 * k);
            self.canvas.fill_mask_at(&ring, 0, 0, ink, clip);
        }
    }
}

/// Ko'rinishni bitta rasmga chizadi.
#[allow(clippy::too_many_arguments)]
pub fn paint(
    root: &LBox,
    fonts: &Fonts,
    canvas: &mut Canvas,
    k: f32,
    viewport: Rect,
    focus: Option<NodeId>,
    (scroll, scroll_x): (&HashMap<NodeId, f32>, &HashMap<NodeId, f32>),
    follow: Option<NodeId>,
    doc_sel: Option<DocSel>,
) -> Painted {
    let mut p = Painter {
        canvas,
        fonts,
        k,
        hits: Vec::new(),
        focus,
        scroll,
        scroll_x,
        xf: Xf::IDENTITY,
        text_stops: Vec::new(),
        corner: 0,
        ranges: Vec::new(),
        no_rotate: false,
        port: 0.0,
        view: Rect {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        },
        follow,
        text_scroll: Vec::new(),
        grips: Vec::new(),
        frags: Vec::new(),
        paras: 0,
        doc_sel,
        text_paint: None,
    };
    p.paint_root(root, viewport);
    Painted {
        hits: p.hits,
        text_stops: p.text_stops,
        ranges: p.ranges,
        text_scroll: p.text_scroll,
        grips: p.grips,
        frags: p.frags,
    }
}

/// Ochilgan `<select>` ro'yxati (brauzerdagi tizim popup'i o'rnida).
pub struct Popup<'a> {
    pub panel: Rect,
    pub item_h: f32,
    pub items: &'a [String],
    pub current: usize,
    pub hover: Option<usize>,
    /// Kontekst menyusi: o'chirilgan bandlar va o'ngdagi qisqa tugmalar.
    pub disabled: &'a [bool],
    pub hints: &'a [String],
    /// `option` elementining hisoblangan uslubi (fon, rang, shrift).
    pub style: &'a Style,
    /// Tanlangan qator va belgi rangi (`--nur-primary`).
    pub accent: Color,
    pub dark: bool,
}

pub const POPUP_PAD: f32 = 6.0;

/// Popup'ni eng ustki qatlam sifatida chizadi.
pub fn paint_popup(canvas: &mut Canvas, fonts: &Fonts, k: f32, pop: &Popup) {
    let empty = HashMap::new();
    let mut p = Painter {
        canvas,
        fonts,
        k,
        hits: Vec::new(),
        focus: None,
        scroll: &empty,
        scroll_x: &empty,
        xf: Xf::IDENTITY,
        text_stops: Vec::new(),
        corner: 0,
        ranges: Vec::new(),
        no_rotate: false,
        port: 0.0,
        view: Rect {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        },
        follow: None,
        text_scroll: Vec::new(),
        grips: Vec::new(),
        frags: Vec::new(),
        paras: 0,
        doc_sel: None,
        text_paint: None,
    };
    let clip = p.canvas.full();
    let Rect { x, y, w, h } = pop.panel;
    let radius = [14.0; 4];
    // Soya.
    let shadow = Color::rgba(0, 0, 0, if pop.dark { 0.55 } else { 0.18 });
    let mut sp = Path::new();
    p.rrect(&mut sp, x, y + 6.0, w, h, radius, false);
    let wide = Clip {
        x0: -100_000,
        y0: -100_000,
        x1: 100_000,
        y1: 100_000,
    };
    if let Some(mask) = crate::raster::rasterize(&sp, wide) {
        let blurred = crate::raster::blur(&mask, 9.0 * k);
        p.canvas.fill_mask_at(&blurred, 0, 0, shadow, clip);
    }
    // Panel va chegara.
    let mut bg = pop.style.bg;
    if !bg.is_visible() {
        bg = if pop.dark {
            Color::rgb(0x1c, 0x1d, 0x24)
        } else {
            Color::WHITE
        };
    }
    let border = pop.style.color.with_alpha(0.12);
    let mut outer = Path::new();
    p.rrect(&mut outer, x, y, w, h, radius, false);
    p.canvas.fill_path(&outer, border, clip);
    let mut inner = Path::new();
    p.rrect(
        &mut inner,
        x + 1.0,
        y + 1.0,
        w - 2.0,
        h - 2.0,
        radius.map(|r| r - 1.0),
        false,
    );
    p.canvas.fill_path(&inner, bg, clip);
    let panel_clip = clip.intersect(p.clip_of(x, y, w, h));
    let face = fonts.face(false);
    let size = pop.style.font_size;
    let asc = face.ascender * size;
    let desc = -face.descender * size;
    for (i, label) in pop.items.iter().enumerate() {
        let iy = y + POPUP_PAD + i as f32 * pop.item_h;
        let (ix, iw) = (x + POPUP_PAD, w - 2.0 * POPUP_PAD);
        let selected = i == pop.current;
        let off = pop.disabled.get(i).copied().unwrap_or(false);
        let fill = if selected {
            Some(pop.accent.with_alpha(0.16))
        } else if pop.hover == Some(i) && !off {
            Some(pop.style.color.with_alpha(0.07))
        } else {
            None
        };
        if let Some(fill) = fill {
            let mut row = Path::new();
            p.rrect(&mut row, ix, iy, iw, pop.item_h, [10.0; 4], false);
            p.canvas.fill_path(&row, fill, panel_clip);
        }
        let baseline = iy + (pop.item_h - (asc + desc)) / 2.0 + asc;
        let mut st = pop.style.clone();
        if selected {
            st.color = pop.accent;
            st.weight = 650;
        }
        let alpha = if off { 0.38 } else { 1.0 };
        p.text(label, ix + 12.0, baseline, &st, alpha, panel_clip);
        if let Some(hint) = pop.hints.get(i) {
            let mut hs = pop.style.clone();
            hs.font_size = (size * 0.85).round();
            let hw = fonts.measure(hint, hs.font_size, false, 0.0);
            p.text(
                hint,
                ix + iw - 12.0 - hw,
                baseline,
                &hs,
                0.5 * alpha,
                panel_clip,
            );
        }
        if selected {
            // Belgi (✓) o'ng tomonda.
            let (cx, cy) = (ix + iw - 22.0, iy + pop.item_h / 2.0);
            let line = vec![
                pt((cx - 5.0) * k, cy * k),
                pt((cx - 1.5) * k, (cy + 3.5) * k),
                pt((cx + 5.5) * k, (cy - 4.0) * k),
            ];
            let tick = stroke(&[line], 2.0 * k);
            p.canvas.fill_path(&tick, pop.accent, panel_clip);
        }
    }
}

type ShadowKey = (i32, i32, [i32; 4], i32);

thread_local! {
    /// Xiralashtirilgan soya niqoblari: shakl o'zgarmasa (animatsiyada ham) qayta
    /// hisoblanmaydi — faqat joyi suriladi.
    static SHADOWS: RefCell<HashMap<ShadowKey, Rc<crate::raster::Mask>>> =
        RefCell::new(HashMap::new());
}

/// Soya niqobi va uni chizish siljishi (piksel). `x`, `y` — piksellarda.
fn shadow_mask(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: [f32; 4],
    blur: f32,
    k: f32,
) -> (Rc<crate::raster::Mask>, i32, i32) {
    // Soya xira — butun pikselga yaxlitlash ko'rinmaydi, lekin animatsiyada
    // (kasr siljishlarda) kesh ishlashini ta'minlaydi.
    let q = |v: f32| (v * 4.0).round() as i32;
    let (ix, iy) = (x.round(), y.round());
    let key = (q(w * k), q(h * k), r.map(|v| q(v * k)), q(blur * k));
    let mask = SHADOWS.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(m) = c.get(&key) {
            return m.clone();
        }
        if c.len() > 512 {
            c.clear();
        }
        let mut p = Path::new();
        p.rounded_rect(0.0, 0.0, w * k, h * k, r.map(|v| v * k), false);
        let wide = Clip {
            x0: -100_000,
            y0: -100_000,
            x1: 100_000,
            y1: 100_000,
        };
        // CSS: blur radiusi = 2σ.
        let m = crate::raster::rasterize(&p, wide)
            .map(|m| crate::raster::blur(&m, blur / 2.0 * k))
            .unwrap_or(crate::raster::Mask {
                x: 0,
                y: 0,
                w: 0,
                h: 0,
                data: Vec::new(),
            });
        let m = Rc::new(m);
        c.insert(key, m.clone());
        m
    });
    (mask, ix as i32, iy as i32)
}

/// Joylash: oqim + absolute/fixed.
pub fn layout_root(root: &mut LBox, fonts: &Fonts, viewport: Rect) {
    let ctx = Ctx::new(fonts);
    crate::layout::layout(
        &ctx,
        root,
        viewport.w,
        Some(viewport.w),
        None,
        Some(viewport.h),
    );
    if root.h < viewport.h {
        root.h = viewport.h;
    }
    if root.style.anchor_name.is_some() || has_anchors(root) {
        let mut m = std::collections::HashMap::new();
        crate::layout::collect_anchors(root, -root.x, -root.y, &mut m);
        *ctx.anchors.borrow_mut() = m;
    }
    crate::layout::place_out_of_flow(&ctx, root, 0.0, 0.0, viewport, viewport);
}

pub fn point(x: f32, y: f32) -> Point {
    pt(x, y)
}

/// Quti daraxtini matn ko'rinishida (sozlash uchun).
pub fn dump(b: &LBox, dom: &Dom, depth: usize, out: &mut String) {
    use std::fmt::Write;
    let name = match (b.node, &b.kind) {
        (_, Kind::Para { runs, .. }) => format!(
            "\"{}\"",
            runs.iter()
                .map(|r| r.text.as_str())
                .collect::<String>()
                .trim()
        ),
        (Some(n), _) => format!(
            "{}.{}",
            dom.tag(n),
            dom.attr(n, "class").unwrap_or("").replace(' ', ".")
        ),
        (None, _) => "anon".into(),
    };
    let kind = match b.kind {
        Kind::Block => "B",
        Kind::Flex => {
            if b.style.row {
                "R"
            } else {
                "C"
            }
        }
        Kind::Para { .. } => "P",
        Kind::Control(_) => "I",
    };
    let _ = writeln!(
        out,
        "{}{kind} {name} @{:.0},{:.0} {:.0}x{:.0}",
        "  ".repeat(depth),
        b.x,
        b.y,
        b.w,
        b.h
    );
    for c in &b.children {
        dump(c, dom, depth + 1, out);
    }
}

/// Maslahat yorlig'i (`title`): `anchor` ostida (joy bo'lmasa — ustida),
/// ko'rinish sohasi ichida qoladi. O'lchamlar CSS px.
pub fn paint_tooltip(
    canvas: &mut Canvas,
    fonts: &Fonts,
    k: f32,
    text: &str,
    anchor: Rect,
    dark: bool,
) {
    if text.is_empty() {
        return;
    }
    let empty = HashMap::new();
    let mut p = Painter {
        canvas,
        fonts,
        k,
        hits: Vec::new(),
        focus: None,
        scroll: &empty,
        scroll_x: &empty,
        xf: Xf::IDENTITY,
        text_stops: Vec::new(),
        corner: 0,
        ranges: Vec::new(),
        no_rotate: false,
        port: 0.0,
        view: Rect {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        },
        follow: None,
        text_scroll: Vec::new(),
        grips: Vec::new(),
        frags: Vec::new(),
        paras: 0,
        doc_sel: None,
        text_paint: None,
    };
    let clip = p.canvas.full();
    let (vw, vh) = (p.canvas.w as f32 / k, p.canvas.h as f32 / k);
    let mut style = Style::initial();
    style.font_size = 12.0;
    style.weight = 500;
    style.color = if dark {
        Color::rgb(0x1c, 0x1d, 0x24)
    } else {
        Color::WHITE
    };
    // Juda uzun matn qisqartiriladi.
    let text: String = if text.chars().count() > 80 {
        text.chars().take(79).chain(['…']).collect()
    } else {
        text.to_string()
    };
    let face = fonts.face(false);
    let tw = fonts.measure(&text, style.font_size, false, 0.0);
    let (pad_x, pad_y) = (8.0, 5.0);
    let asc = face.ascender * style.font_size;
    let desc = -face.descender * style.font_size;
    let w = (tw + 2.0 * pad_x).ceil();
    let h = (asc + desc + 2.0 * pad_y).ceil();
    let gap = 6.0;
    let mut y = anchor.y + anchor.h + gap;
    if y + h > vh - 4.0 && anchor.y - gap - h >= 4.0 {
        y = anchor.y - gap - h;
    }
    let x = (anchor.x + anchor.w / 2.0 - w / 2.0)
        .min(vw - w - 4.0)
        .max(4.0);
    let bg = if dark {
        Color::rgba(0xf1, 0xf2, 0xf6, 0.95)
    } else {
        Color::rgba(0x1e, 0x1f, 0x26, 0.92)
    };
    let mut path = Path::new();
    p.rrect(&mut path, x, y, w, h, [6.0; 4], false);
    p.canvas.fill_path(&path, bg, clip);
    p.text(&text, x + pad_x, y + pad_y + asc, &style, 1.0, clip);
}

/// Sana tanlagich paneli (`<input type=date>`).
pub fn paint_calendar(
    canvas: &mut Canvas,
    fonts: &Fonts,
    k: f32,
    cal: &crate::calendar::Calendar,
    style: &Style,
    accent: Color,
    dark: bool,
) {
    use crate::calendar::{DAYS, HEAD, PAD, Part, WEEK};
    let empty = HashMap::new();
    let mut p = Painter {
        canvas,
        fonts,
        k,
        hits: Vec::new(),
        focus: None,
        scroll: &empty,
        scroll_x: &empty,
        xf: Xf::IDENTITY,
        text_stops: Vec::new(),
        corner: 0,
        ranges: Vec::new(),
        no_rotate: false,
        port: 0.0,
        view: Rect {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        },
        follow: None,
        text_scroll: Vec::new(),
        grips: Vec::new(),
        frags: Vec::new(),
        paras: 0,
        doc_sel: None,
        text_paint: None,
    };
    let clip = p.canvas.full();
    let Rect { x, y, w, h } = cal.panel;
    let radius = [16.0; 4];
    let shadow = Color::rgba(0, 0, 0, if dark { 0.55 } else { 0.18 });
    let mut sp = Path::new();
    p.rrect(&mut sp, x, y + 6.0, w, h, radius, false);
    let wide = Clip {
        x0: -100_000,
        y0: -100_000,
        x1: 100_000,
        y1: 100_000,
    };
    if let Some(mask) = crate::raster::rasterize(&sp, wide) {
        let blurred = crate::raster::blur(&mask, 9.0 * k);
        p.canvas.fill_mask_at(&blurred, 0, 0, shadow, clip);
    }
    let bg = if dark {
        Color::rgb(0x1c, 0x1d, 0x24)
    } else {
        Color::WHITE
    };
    let ink = style.color;
    let mut outer = Path::new();
    p.rrect(&mut outer, x, y, w, h, radius, false);
    p.canvas.fill_path(&outer, ink.with_alpha(0.12), clip);
    let mut inner = Path::new();
    p.rrect(
        &mut inner,
        x + 1.0,
        y + 1.0,
        w - 2.0,
        h - 2.0,
        radius.map(|r| r - 1.0),
        false,
    );
    p.canvas.fill_path(&inner, bg, clip);

    let face = fonts.face(false);
    let text_style = |size: f32, weight: u16, color: Color| {
        let mut s = style.clone();
        s.font_size = size;
        s.weight = weight;
        s.color = color;
        s.letter_spacing = 0.0;
        s
    };
    // Matnni qutining o'rtasiga (gorizontal va vertikal) qo'yadi.
    let centered = |p: &mut Painter, text: &str, r: Rect, s: &Style| {
        let tw = fonts.measure(text, s.font_size, s.face(), 0.0);
        let asc = face.ascender * s.font_size;
        let desc = -face.descender * s.font_size;
        let base = r.y + (r.h - (asc + desc)) / 2.0 + asc;
        p.text(text, r.x + (r.w - tw) / 2.0, base, s, 1.0, clip);
    };
    let blob = |p: &mut Painter, r: Rect, rad: f32, color: Color| {
        let mut path = Path::new();
        p.rrect(&mut path, r.x, r.y, r.w, r.h, [rad; 4], false);
        p.canvas.fill_path(&path, color, clip);
    };
    let hover = |part: Part| cal.hover == Some(part);

    // Sarlavha: oy va yil, o'qlar.
    let title = text_style(16.0, 650, ink);
    let asc = face.ascender * 16.0;
    let desc = -face.descender * 16.0;
    let base = y + PAD + 4.0 + (36.0 - (asc + desc)) / 2.0 + asc;
    p.text(&cal.title(), x + PAD + 8.0, base, &title, 1.0, clip);
    for (part, dir) in [(Part::Prev, -1.0f32), (Part::Next, 1.0)] {
        let r = cal.part_rect(part);
        if hover(part) {
            blob(&mut p, r, 18.0, ink.with_alpha(0.08));
        }
        let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let line = vec![
            pt((cx - 2.5 * dir) * k, (cy - 5.0) * k),
            pt((cx + 2.5 * dir) * k, cy * k),
            pt((cx - 2.5 * dir) * k, (cy + 5.0) * k),
        ];
        let chevron = stroke(&[line], 2.0 * k);
        p.canvas.fill_path(&chevron, ink.with_alpha(0.75), clip);
    }
    // Hafta kunlari.
    let cw = (w - 2.0 * PAD) / 7.0;
    let wd = text_style(12.0, 600, ink.with_alpha(0.55));
    for (i, d) in DAYS.iter().enumerate() {
        let r = Rect {
            x: x + PAD + i as f32 * cw,
            y: y + PAD + HEAD,
            w: cw,
            h: WEEK,
        };
        centered(&mut p, d, r, &wd);
    }
    // Kunlar.
    for d in 1..=cal.days() {
        let r = cal.part_rect(Part::Day(d));
        let date = (cal.year, cal.month, d);
        let dot = Rect {
            x: r.x + (r.w - 34.0) / 2.0,
            y: r.y + 1.0,
            w: 34.0,
            h: 34.0,
        };
        let selected = cal.selected == Some(date);
        let today = cal.today == date;
        let color = if selected {
            blob(&mut p, dot, 17.0, accent);
            Color::WHITE
        } else {
            if hover(Part::Day(d)) {
                blob(&mut p, dot, 17.0, ink.with_alpha(0.08));
            } else if cal.cursor == d {
                blob(&mut p, dot, 17.0, accent.with_alpha(0.12));
            }
            if today {
                // Bugungi kun — halqa.
                let mut ring = Path::new();
                p.rrect(&mut ring, dot.x, dot.y, dot.w, dot.h, [17.0; 4], false);
                p.rrect(
                    &mut ring,
                    dot.x + 1.5,
                    dot.y + 1.5,
                    dot.w - 3.0,
                    dot.h - 3.0,
                    [15.5; 4],
                    true,
                );
                p.canvas.fill_path(&ring, accent, clip);
                accent
            } else {
                ink
            }
        };
        let weight = if selected || today { 650 } else { 450 };
        centered(&mut p, &d.to_string(), r, &text_style(14.0, weight, color));
    }
    // Pastki tugmalar.
    for (part, label) in [(Part::Clear, "Tozalash"), (Part::Today, "Bugun")] {
        let r = cal.part_rect(part);
        if hover(part) {
            blob(&mut p, r, 10.0, accent.with_alpha(0.1));
        }
        centered(&mut p, label, r, &text_style(14.0, 600, accent));
    }
}

/// `font-variant-caps: small-caps`: kichik harflar — kichraytirilgan bosh harflar
/// (`all-small-caps` — barcha harflar).
fn small_caps(text: &str, style: &Rc<Style>, out: &mut Vec<Item>) {
    let small = Rc::new(Style {
        font_size: style.font_size * 0.8,
        ..(**style).clone()
    });
    let all = style.small_caps == 2;
    let mut cur = String::new();
    let mut cur_small = false;
    for ch in text.chars() {
        let is_small = ch.is_lowercase() || (all && ch.is_uppercase());
        // Bo'shliqlar oldingi bo'lakda qoladi.
        let is_small = if ch.is_alphabetic() {
            is_small
        } else {
            cur_small
        };
        if is_small != cur_small && !cur.is_empty() {
            let st = if cur_small { &small } else { style };
            out.push(Item::Text(Run::new(std::mem::take(&mut cur), st.clone())));
        }
        cur_small = is_small;
        cur.extend(ch.to_uppercase());
    }
    if !cur.is_empty() {
        let st = if cur_small { &small } else { style };
        out.push(Item::Text(Run::new(cur, st.clone())));
    }
}

/// Fon qutisi (`background-clip` / `background-origin`): 0 — chegara, 1 — padding,
/// 2 — kontent qutisi; burchak radiuslari mos ravishda kichrayadi.
fn bg_box(
    s: &Style,
    (x, y, w, h): (f32, f32, f32, f32),
    which: u8,
) -> (f32, f32, f32, f32, [f32; 4]) {
    if which == 0 {
        return (x, y, w, h, s.radius);
    }
    let b = s.border;
    let mut e = [b[0], b[1], b[2], b[3]];
    if which == 2 {
        for (i, p) in s.padding.iter().enumerate() {
            e[i] += p.or0(w);
        }
    }
    let shrink = e.iter().copied().fold(0.0, f32::max);
    (
        x + e[3],
        y + e[0],
        (w - e[1] - e[3]).max(0.0),
        (h - e[0] - e[2]).max(0.0),
        s.radius.map(|r| (r - shrink).max(0.0)),
    )
}

fn has_anchors(b: &LBox) -> bool {
    b.style.anchor_name.is_some() || b.children.iter().any(has_anchors)
}

#[cfg(test)]
mod tests {
    use super::counter_text;

    #[test]
    fn list_counters() {
        assert_eq!(counter_text(3, 4), "3");
        assert_eq!(counter_text(3, 5), "03");
        assert_eq!(counter_text(1, 6), "a");
        assert_eq!(counter_text(27, 6), "aa");
        assert_eq!(counter_text(28, 7), "AB");
        assert_eq!(counter_text(4, 8), "iv");
        assert_eq!(counter_text(1994, 9), "MCMXCIV");
        assert_eq!(counter_text(2, 10), "β");
        assert_eq!(counter_text(0, 6), "0");
    }
}
