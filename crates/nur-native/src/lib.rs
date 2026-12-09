//! # Nur native — brauzersiz ishlaydigan backend (prototip)
//!
//! Nur ilovasi kodi o'zgarmaydi: widgetlar xuddi web'dagidek element daraxtini
//! quradi va mavzu CSS'ini beradi. Farqi — bu yerda brauzer yo'q:
//!
//! ```text
//!   nur (widgetlar, reaktivlik)
//!        │  Backend trait
//!   NativeBackend ── dom ── css (kaskad) ── style ── layout ── render ── raster
//!        │                                                      │
//!   kiritish (x11) ◄──────── oyna ◄──── PutImage ◄──────── Canvas (piksellar)
//! ```
//!
//! Hammasi o'zimizniki: CSS dvigateli, flex layout, TrueType shrift o'quvchi va
//! rasterizer, SVG yo'llar, PNG yozuvchi, X11 protokoli. Tashqi crate yo'q.
//!
//! - [`run`] — oynada ishga tushirish (Linux, X11);
//! - [`Headless`] — oynasiz: testlar va skrinshotlar uchun.

pub mod anim;
pub mod bidi;
pub mod calendar;
pub mod css;
#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
pub mod deco;
pub mod dom;
pub mod font;
pub mod gpos;
pub mod gsub;
pub mod icon;
pub mod img;
pub mod jpeg;
pub mod layout;
pub mod png;
pub mod raster;
pub mod render;
pub mod style;
pub mod svg;
#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
pub mod wayland;
pub mod window;
pub mod x11;

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use nur::backend::{self, Backend, LogLevel, NodeId};
use nur::events::{self, Event};
use nur::{Theme, Widget};

use crate::css::{Media, Sheet, State};
use crate::dom::{Dom, Kind};
use crate::font::Fonts;
use crate::layout::Rect;
use crate::raster::{Canvas, Color};
use crate::render::{Builder, Hit};
use crate::style::Env;

/// Ish stoli qorong'i mavzuni afzal ko'radimi: `GTK_THEME=…:dark`, GNOME
/// (`gsettings … color-scheme` → `prefer-dark`) yoki KDE (`kdeglobals` dagi
/// `ColorScheme=…Dark…`). Aniqlab bo'lmasa — yorug'.
pub fn system_prefers_dark() -> bool {
    if std::env::var("GTK_THEME").is_ok_and(|t| t.to_lowercase().ends_with(":dark")) {
        return true;
    }
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let kde = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| home.map(|h| h.join(".config")))
        .map(|c| c.join("kdeglobals"));
    if let Some(text) = kde.and_then(|p| std::fs::read_to_string(p).ok())
        && let Some(scheme) = text
            .lines()
            .find_map(|l| l.trim().strip_prefix("ColorScheme="))
    {
        return scheme.to_lowercase().contains("dark");
    }
    gnome_color_scheme().is_some_and(|v| v.contains("dark"))
}

/// `gsettings get org.gnome.desktop.interface color-scheme` (bo'lsa).
fn gnome_color_scheme() -> Option<String> {
    let path = std::env::var_os("PATH")?;
    let bin = std::env::split_paths(&path)
        .map(|d| d.join("gsettings"))
        .find(|p| p.is_file())?;
    let out = std::process::Command::new(bin)
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Ishga tushirish sozlamalari.
#[derive(Clone, Debug)]
pub struct Options {
    pub title: String,
    /// Oyna o'lchami (CSS px).
    pub width: u32,
    pub height: u32,
    /// Ekran zichligi: 2.0 — HiDPI. `NUR_SCALE` muhit o'zgaruvchisi bilan ham.
    pub scale: f32,
    /// Tizim mavzusi qorong'imi (`prefers-color-scheme`). `NUR_DARK=1` bilan ham.
    pub dark: bool,
    /// Ma'lumotlar papkasi nomi (`~/.local/share/nur/<app_id>`); `None` — faqat xotirada.
    pub app_id: Option<String>,
    /// Oyna ikonkasi — kichik SVG matni (`<rect>`, `<circle>`, `<path>`).
    pub icon: Option<String>,
    /// Mavzu aniq tanlanganmi (`dark()` yoki `NUR_DARK`); aks holda [`run`] tizimnikini oladi.
    dark_set: bool,
}

impl Options {
    pub fn new(title: &str) -> Self {
        let env_scale = std::env::var("NUR_SCALE").ok().and_then(|s| s.parse().ok());
        Self {
            title: title.to_owned(),
            width: 420,
            height: 760,
            scale: env_scale.unwrap_or(1.0),
            dark: std::env::var("NUR_DARK").is_ok_and(|v| v == "1"),
            dark_set: std::env::var_os("NUR_DARK").is_some(),
            icon: None,
            app_id: Some(title.to_lowercase().replace(' ', "-")),
        }
    }

    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    pub fn scale(mut self, k: f32) -> Self {
        self.scale = k;
        self
    }

    /// Oyna ikonkasi (SVG matni; web'dagi favicon bilan bir xil bo'lishi mumkin).
    pub fn icon(mut self, svg: &str) -> Self {
        self.icon = Some(svg.to_owned());
        self
    }

    pub fn dark(mut self, on: bool) -> Self {
        self.dark = on;
        self.dark_set = true;
        self
    }

    /// Saqlangan ma'lumotlarsiz (har safar toza holat).
    pub fn ephemeral(mut self) -> Self {
        self.app_id = None;
        self
    }
}

struct St {
    dom: Dom,
    css: Vec<String>,
    sheet: Sheet,
    sheet_media: Option<(bool, u32, u32, bool)>,
    /// Harakatni kamaytirish (`prefers-reduced-motion: reduce`).
    reduced_motion: bool,
    html: NodeId,
    body: NodeId,
    focus: Option<NodeId>,
    focus_visible: bool,
    focus_events: Vec<(Option<NodeId>, Option<NodeId>)>,
    hover: Vec<NodeId>,
    active: Option<NodeId>,
    pressed: Option<NodeId>,
    capture: Option<NodeId>,
    last_click: Option<(NodeId, u64)>,
    now: u64,
    timers: Vec<(u64, u32, Event)>,
    history: Vec<(String, u32)>,
    history_index: usize,
    history_callback: u32,
    storage: BTreeMap<String, String>,
    storage_dir: Option<PathBuf>,
    viewport: (f32, f32),
    k: f32,
    dark: bool,
    scroll: HashMap<NodeId, f32>,
    hits: Vec<Hit>,
    extents: HashMap<NodeId, (f32, f32)>,
    /// Gorizontal: siljishlar va (kontent kengligi, ko'rinish kengligi).
    scroll_x: HashMap<NodeId, f32>,
    extents_x: HashMap<NodeId, (f32, f32)>,
    /// `scroll-snap`: aylanuvchi element → (y nuqtalari, x nuqtalari, mandatory).
    snaps: HashMap<NodeId, (Vec<f32>, Vec<f32>, bool)>,
    /// `scroll-margin-top` / `scroll-padding-top` (noldan farqli bo'lganlari).
    scroll_insets: HashMap<NodeId, (f32, f32)>,
    /// `:target` elementi.
    target: Option<NodeId>,
    /// `@container` uchun konteyner o'lchamlari (oxirgi layoutdan).
    containers: css::Containers,
    /// Konteyner o'lchami o'zgardi — kadr qayta chiziladi.
    containers_changed: bool,
    dirty: bool,
    logs: Vec<(LogLevel, String)>,
    saved: Vec<(String, String)>,
    today: Option<String>,
    popup: Option<PopupState>,
    anim: RefCell<anim::Animator>,
    animating: bool,
    /// Fokusdagi matn maydonida kursor (belgi indeksi); `None` — oxirida.
    caret: Option<usize>,
    text_stops: Vec<render::TextStops>,
    /// Sichqoncha ostidagi element kursori.
    cursor: style::Cursor,
    /// Chizilgan aylantirish chiziqlari, sichqoncha ustidagisi va sudralayotgani
    /// (tugun, boshlang'ich y, boshlang'ich siljish, px → siljish nisbati).
    scrollbars: Vec<Scrollbar>,
    scrollbar_hover: Option<NodeId>,
    scrollbar_drag: Option<(NodeId, bool, f32, f32, f32)>,
    /// `scrollbar-width: none` — aylanadi, lekin chiziq chizilmaydi.
    no_bars: std::collections::HashSet<NodeId>,
    /// `scrollbar-color` / `scrollbar-width: thin` berilgan aylanuvchilar.
    bar_styles: HashMap<NodeId, BarStyle>,
    /// `overscroll-behavior: contain` — aylantirish zanjiri shu yerda to'xtaydi.
    overscroll_stop: std::collections::HashSet<NodeId>,
    /// Maslahat yorlig'i (`title`): element, ustiga kelingan vaqt, ko'rinadimi.
    tooltip: Option<(NodeId, u64, bool)>,
    /// Ochilishi kerak bo'lgan tashqi havolalar (`<a href="https://…">`).
    open_urls: Vec<String>,
    /// Bosilgandan keyin shu element uchun yorliq qayta chiqmaydi.
    tip_suppressed: Option<NodeId>,
    /// Belgilab sudrashda chetdan chiqilsa: aylanayotgan element, tezlik (px/ms),
    /// ko'rsatkich joyi va oxirgi qadam vaqti.
    autoscroll: Option<(NodeId, f32, (f32, f32), u64)>,
    /// Joriy bosishda Shift bosilganmi (belgilashni kengaytirish).
    shift: bool,
    /// Ochiq sana tanlagich.
    calendar: Option<calendar::Calendar>,
    /// Sahifa matni: chizilgan bo'laklar, belgilash (boshlanish, oxir) va sudrash.
    frags: Vec<render::TextFrag>,
    doc_sel: Option<((usize, usize), (usize, usize))>,
    doc_drag: bool,
    /// Ketma-ket bosishlar (ikki marta — so'z, uch marta — paragraf).
    doc_click: Option<(u64, usize, u8)>,
    /// Silliq aylantirish: har bir element uchun maqsad siljish va oxirgi qadam vaqti.
    smooth_scroll: bool,
    scroll_goal: HashMap<NodeId, f32>,
    /// Inersiya bilan aylanayotganlar: maqsadga yaqinlashish vaqt doimiysi (ms).
    fling_tau: HashMap<NodeId, f32>,
    scroll_step_at: u64,
    /// Hujjat sarlavhasi va oynaga hali yuborilmagani.
    title: String,
    title_pending: bool,
    /// Fokusdagi maydonning oxirgi chizilgan holati (tugun, kursor, uzunlik):
    /// o'zgarsa, ko'p qatorli maydon kursorni ko'rinishga aylantiradi.
    follow_key: Option<(NodeId, Option<usize>, usize)>,
    /// Kursor oxirgi marta siljigan vaqt (miltillash shundan hisoblanadi) va
    /// oxirgi chizilgan holati.
    blink_at: u64,
    blink_drawn: bool,
    ranges: Vec<(NodeId, f32, f32)>,
    /// `resize: vertical` textarea'lar (tugun, padding+chegara).
    grips: Vec<(NodeId, f32)>,
    /// Textarea balandligini sudrash: (tugun, boshlang'ich y, boshlang'ich balandlik, qo'shimcha).
    resize_drag: Option<(NodeId, f32, f32, f32)>,
    /// Sudralayotgan slayder.
    range_drag: Option<NodeId>,
    /// Belgilash boshlangan nuqta; belgilangan oraliq — `anchor..caret`.
    anchor: Option<usize>,
    /// Sichqoncha bilan matn belgilanmoqda.
    text_drag: bool,
    /// Matn maydonida oxirgi bosish: element, vaqt, ketma-ket bosishlar soni.
    text_click: Option<(NodeId, u64, u8)>,
    /// Matn maydonlari tarixi (Ctrl+Z / Ctrl+Y).
    edits: HashMap<NodeId, EditHistory>,
    /// Ichki bufer (tizim buferi bo'lmasa yoki headless rejimda).
    clipboard: String,
    /// Tizim buferiga yuborilishi kerak bo'lgan matn (backend oladi).
    copied: Option<String>,
    /// Ctrl+V bosildi: backend tizim buferidan matnni olib `paste_text` chaqiradi.
    paste_request: bool,
    /// Backendda tizim buferi bor (X11/Wayland).
    system_clipboard: bool,
}

/// Ochilgan `<select>` ro'yxati.
struct PopupState {
    /// `<select>` yoki (kontekst menyusida) matn maydoni.
    select: NodeId,
    /// Kontekst menyusi: bandlar — tahrirlash amallari.
    menu: bool,
    disabled: Vec<bool>,
    hints: Vec<String>,
    /// Kontekst menyusi bandlari bosadigan tugmalar (Ctrl bilan).
    keys: Vec<&'static str>,
    items: Vec<String>,
    current: usize,
    hover: Option<usize>,
    panel: Rect,
    item_h: f32,
}

impl PopupState {
    fn item_at(&self, x: f32, y: f32) -> Option<usize> {
        let p = self.panel;
        if x < p.x || x >= p.x + p.w || y < p.y + render::POPUP_PAD {
            return None;
        }
        let i = ((y - p.y - render::POPUP_PAD) / self.item_h) as usize;
        (i < self.items.len()).then_some(i)
    }

    fn contains(&self, x: f32, y: f32) -> bool {
        let p = self.panel;
        x >= p.x && y >= p.y && x < p.x + p.w && y < p.y + p.h
    }
}

pub struct NativeBackend {
    st: RefCell<St>,
}

impl NativeBackend {
    pub fn new(opts: &Options) -> Rc<Self> {
        let mut dom = Dom::default();
        let mk = |dom: &mut Dom, tag: &str| {
            dom.push(Kind::Element {
                tag: tag.to_owned(),
                attrs: BTreeMap::new(),
                props: BTreeMap::new(),
                styles: BTreeMap::new(),
            })
        };
        let html = mk(&mut dom, "html");
        let body = mk(&mut dom, "body");
        let app = mk(&mut dom, "div");
        if let Kind::Element { attrs, .. } = &mut dom.node_mut(app).kind {
            attrs.insert("id".into(), "app".into());
        }
        for (parent, child) in [(html, body), (body, app)] {
            dom.node_mut(child).parent = Some(parent);
            dom.node_mut(parent).children.push(child);
        }
        let storage_dir = opts.app_id.as_ref().and_then(|id| {
            let base = std::env::var("XDG_DATA_HOME")
                .ok()
                .map(PathBuf::from)
                .or_else(|| {
                    std::env::var("HOME")
                        .ok()
                        .map(|h| PathBuf::from(h).join(".local/share"))
                })?;
            Some(base.join("nur").join(id))
        });
        Rc::new(Self {
            st: RefCell::new(St {
                dom,
                css: Vec::new(),
                sheet: Sheet::default(),
                sheet_media: None,
                reduced_motion: false,
                html,
                body,
                focus: None,
                focus_visible: false,
                focus_events: Vec::new(),
                hover: Vec::new(),
                active: None,
                pressed: None,
                capture: None,
                last_click: None,
                now: 0,
                timers: Vec::new(),
                history: vec![(String::new(), 0)],
                history_index: 0,
                history_callback: 0,
                storage: BTreeMap::new(),
                storage_dir,
                viewport: (opts.width as f32, opts.height as f32),
                k: opts.scale.max(0.5),
                dark: opts.dark,
                scroll: HashMap::new(),
                hits: Vec::new(),
                extents: HashMap::new(),
                scroll_x: HashMap::new(),
                extents_x: HashMap::new(),
                snaps: HashMap::new(),
                scroll_insets: HashMap::new(),
                target: None,
                containers: HashMap::new(),
                containers_changed: false,
                dirty: true,
                logs: Vec::new(),
                saved: Vec::new(),
                today: None,
                popup: None,
                anim: RefCell::new(anim::Animator::default()),
                animating: false,
                caret: None,
                text_stops: Vec::new(),
                cursor: style::Cursor::Default,
                scrollbars: Vec::new(),
                scrollbar_hover: None,
                scrollbar_drag: None,
                no_bars: Default::default(),
                bar_styles: HashMap::new(),
                overscroll_stop: Default::default(),
                tooltip: None,
                open_urls: Vec::new(),
                tip_suppressed: None,
                autoscroll: None,
                shift: false,
                calendar: None,
                frags: Vec::new(),
                doc_sel: None,
                doc_drag: false,
                doc_click: None,
                smooth_scroll: false,
                scroll_goal: HashMap::new(),
                fling_tau: HashMap::new(),
                scroll_step_at: 0,
                title: String::new(),
                title_pending: false,
                follow_key: None,
                blink_at: 0,
                blink_drawn: true,
                ranges: Vec::new(),
                grips: Vec::new(),
                resize_drag: None,
                range_drag: None,
                anchor: None,
                text_drag: false,
                text_click: None,
                edits: HashMap::new(),
                clipboard: String::new(),
                copied: None,
                paste_request: false,
                system_clipboard: false,
            }),
        })
    }

    pub fn is_dirty(&self) -> bool {
        self.st.borrow().dirty
    }

    /// Animatsiya davom etyapti — keyingi kadr kerak.
    pub fn is_animating(&self) -> bool {
        let st = self.st.borrow();
        st.animating || !st.scroll_goal.is_empty() || st.autoscroll.is_some()
    }

    /// Keyingi `pointer_down` Shift bilanmi (oyna sikli o'rnatadi).
    pub fn set_shift(&self, on: bool) {
        self.st.borrow_mut().shift = on;
    }

    /// G'ildirak va klaviatura aylantirishi silliq (animatsiyali) bo'lsinmi.
    /// Oynada yoqilgan; `Headless` da sukut bo'yicha o'chiq (siljish darhol).
    /// `prefers-reduced-motion: reduce` — CSS animatsiya/o'tishlarni o'chirish uchun.
    pub fn set_reduced_motion(&self, on: bool) {
        let mut st = self.st.borrow_mut();
        st.reduced_motion = on;
        st.dirty = true;
    }

    pub fn set_smooth_scroll(&self, on: bool) {
        let mut st = self.st.borrow_mut();
        st.smooth_scroll = on;
        if !on {
            let goals: Vec<_> = st.scroll_goal.drain().collect();
            st.scroll.extend(goals);
        }
    }

    pub fn logs(&self) -> Vec<(LogLevel, String)> {
        self.st.borrow().logs.clone()
    }

    pub fn saved_files(&self) -> Vec<(String, String)> {
        self.st.borrow().saved.clone()
    }

    pub fn set_today(&self, date: &str) {
        self.st.borrow_mut().today = Some(date.to_owned());
    }

    /// Ko'rinish sohasi (CSS px).
    pub fn viewport(&self) -> (f32, f32) {
        self.st.borrow().viewport
    }

    pub fn set_viewport(&self, w: f32, h: f32) {
        let mut st = self.st.borrow_mut();
        st.viewport = (w, h);
        st.dirty = true;
    }

    pub fn set_dark(&self, dark: bool) {
        let mut st = self.st.borrow_mut();
        st.dark = dark;
        st.dirty = true;
    }

    pub fn scale(&self) -> f32 {
        self.st.borrow().k
    }

    /// Ekran zichligini o'zgartiradi (oyna boshqa ekranga o'tganda).
    pub fn set_scale(&self, k: f32) {
        let mut st = self.st.borrow_mut();
        st.k = k.max(0.5);
        st.dirty = true;
    }

    /// Bitta kadr: uslub → layout → chizish. Bosish maydonlari saqlanadi.
    pub fn render(&self, fonts: &Fonts) -> Canvas {
        let mut canvas = self.render_once(fonts);
        // `@container`: konteyner o'lchami o'zgargan bo'lsa — yangi o'lcham bilan qayta.
        for _ in 0..3 {
            if !std::mem::take(&mut self.st.borrow_mut().containers_changed) {
                break;
            }
            canvas = self.render_once(fonts);
        }
        canvas
    }

    fn render_once(&self, fonts: &Fonts) -> Canvas {
        let mut st = self.st.borrow_mut();
        let st = &mut *st;
        Self::step_scroll(st);
        let (vw, vh) = st.viewport;
        let media = (st.dark, vw as u32, vh as u32, st.reduced_motion);
        style::set_dark(st.dark);
        if st.sheet_media != Some(media) {
            let mut sheet = Sheet::default();
            for css in &st.css {
                sheet.add(
                    css,
                    Media {
                        dark: st.dark,
                        width: vw,
                        height: vh,
                        reduced_motion: st.reduced_motion,
                    },
                );
            }
            st.sheet = sheet;
            st.sheet_media = Some(media);
        }
        let state = State {
            dom: &st.dom,
            hover: &st.hover,
            active: st.active,
            focus: st.focus,
            focus_visible: st.focus_visible,
            root: st.html,
            target: st.target,
            containers: Some(&st.containers),
        };
        let env = Env {
            root_font: 16.0,
            vw,
            vh,
            cq: (vw, vh),
            zoom: 1.0,
        };
        // `rem` — html elementining shrift o'lchami.
        let root_font = {
            let b = Builder {
                dom: &st.dom,
                sheet: &st.sheet,
                state: &state,
                env,
                anim: None,
                caret: None,
                anchor: None,
                blink_off: false,
                counters: Default::default(),
            };
            let mut base = style::Style::initial();
            base.font_size = 16.0;
            b.style_of(st.html, &base).font_size
        };
        let env = Env { root_font, ..env };
        let t0 = Instant::now();
        st.anim.borrow_mut().begin_frame(st.now);
        if !st.sheet.keyframes.is_empty() {
            // `animation-timeline` uchun: aylantirish holati va oldingi kadr qutilari.
            let mut a = st.anim.borrow_mut();
            a.scrollers = st
                .extents
                .iter()
                .filter(|(_, (c, v))| *c > *v + 0.5)
                .map(|(n, (c, v))| (*n, (st.scroll.get(n).copied().unwrap_or(0.0), c - v)))
                .collect();
            a.rects = st.hits.iter().map(|h| (h.node, h.rect)).collect();
            a.root = Some(st.html);
            a.view = Some(Rect {
                x: 0.0,
                y: 0.0,
                w: vw,
                h: vh,
            });
        }
        // Kursor siljigan yoki matn o'zgargan — miltillash qaytadan (yonib) boshlanadi.
        let moved = st.focus.map(|f| {
            let len = st.dom.prop(f, "value").map_or(0, |v| v.chars().count());
            (f, st.caret, len)
        });
        if moved.is_some() && moved != st.follow_key {
            st.blink_at = st.now;
        }
        let builder = Builder {
            dom: &st.dom,
            sheet: &st.sheet,
            state: &state,
            env,
            anim: Some(&st.anim),
            caret: st.caret,
            anchor: st.anchor,
            blink_off: !blink_on(st.now, st.blink_at),
            counters: Default::default(),
        };
        let mut root = builder.build_root(st.html);
        let animating = {
            let mut a = st.anim.borrow_mut();
            a.end_frame();
            a.is_active()
        };
        let viewport = Rect {
            x: 0.0,
            y: 0.0,
            w: vw,
            h: vh,
        };
        let t1 = Instant::now();
        render::layout_root(&mut root, fonts, viewport);
        let new_containers = if st.sheet.uses_containers() {
            let mut m = HashMap::new();
            collect_containers(&root, &mut m);
            (m != st.containers).then_some(m)
        } else {
            None
        };
        let t2 = Instant::now();
        if std::env::var("NUR_DUMP").is_ok() {
            let mut out = String::new();
            render::dump(&root, &st.dom, 0, &mut out);
            eprintln!("{out}");
        }
        // Aylantirish chegaralari: hujjat va har bir aylanuvchi element.
        let mut extents = HashMap::new();
        collect_extents(&root, &mut extents);
        extents.insert(st.html, (root.content_bottom.max(root.h), vh));
        let doc_max = (doc_height(&root) - vh).max(0.0);
        extents.insert(st.html, (doc_max + vh, vh));
        for (node, off) in st.scroll.iter_mut() {
            if let Some((content, view)) = extents.get(node) {
                *off = off.clamp(0.0, (content - view).max(0.0));
            }
        }
        st.extents = extents;
        let mut extents_x = HashMap::new();
        collect_extents_x(&root, &mut extents_x);
        st.no_bars.clear();
        collect_no_bars(&root, &mut st.no_bars);
        st.bar_styles.clear();
        collect_bar_styles(&root, &mut st.bar_styles);
        st.overscroll_stop.clear();
        collect_overscroll(&root, &mut st.overscroll_stop);
        {
            let mut a = st.anim.borrow_mut();
            a.auto_h.clear();
            collect_auto_h(&root, &mut a.auto_h);
        }
        for (node, off) in st.scroll_x.iter_mut() {
            let max = extents_x.get(node).map_or(0.0, |(c, v)| (c - v).max(0.0));
            *off = off.clamp(0.0, max);
        }
        st.extents_x = extents_x;
        st.snaps.clear();
        collect_snaps(&root, &mut st.snaps);
        st.scroll_insets.clear();
        collect_scroll_insets(&root, &mut st.scroll_insets);
        let bg = page_background(&root);
        let k = st.k;
        let mut canvas = Canvas::new((vw * k).round() as usize, (vh * k).round() as usize, bg);
        let key = st.focus.map(|f| {
            let len = st.dom.prop(f, "value").map_or(0, |v| v.chars().count());
            (f, st.caret, len)
        });
        let follow = key.filter(|k| st.follow_key != Some(*k)).map(|k| k.0);
        let doc_sel = st.doc_sel.map(|(a, b)| {
            let style = style_chain(&builder, st.body);
            let (a, b) = if a <= b { (a, b) } else { (b, a) };
            (a, b, builder.selection_bg(st.body, &style))
        });
        st.follow_key = key;
        st.blink_drawn = blink_on(st.now, st.blink_at);
        let painted = render::paint(
            &root,
            fonts,
            &mut canvas,
            k,
            viewport,
            st.focus,
            (&st.scroll, &st.scroll_x),
            follow,
            doc_sel,
        );
        for (node, off, content, view) in painted.text_scroll {
            st.scroll.insert(node, off);
            st.extents.insert(node, (content, view));
        }
        let hits = painted.hits;
        // Sahifa o'zgarsa (boshqa bo'laklar) — belgilash tashlanadi.
        if st.doc_sel.is_some()
            && (painted.frags.len() != st.frags.len()
                || painted
                    .frags
                    .iter()
                    .zip(&st.frags)
                    .any(|(a, b)| a.text != b.text))
        {
            st.doc_sel = None;
            st.doc_drag = false;
            st.dirty = true;
        }
        st.frags = painted.frags;
        st.text_stops = painted.text_stops;
        st.ranges = painted.ranges;
        st.grips = painted.grips;
        // Popup egasi ko'rinmay qolsa (sahifa almashdi) — yopiladi.
        if let Some(pop) = &st.popup
            && !hits.iter().any(|h| h.node == pop.select)
        {
            st.popup = None;
        }
        // Aylantirish chiziqlari: kontent sig'maydigan har bir element ustida.
        let axes = [
            (&st.extents, &st.scroll, false),
            (&st.extents_x, &st.scroll_x, true),
        ];
        let mut bars: Vec<Scrollbar> = axes
            .iter()
            .flat_map(|&(extents, offsets, horizontal)| {
                extents
                    .iter()
                    .filter(|(n, (c, v))| *c > *v + 0.5 && !st.no_bars.contains(n))
                    .filter_map(|(&node, &(content, view))| {
                        let (rect, clip) = if node == st.html {
                            (viewport, None)
                        } else {
                            let h = hits.iter().rev().find(|h| h.node == node)?;
                            (h.rect, Some(h.clip))
                        };
                        let off = offsets.get(&node).copied().unwrap_or(0.0);
                        let mut bar =
                            Scrollbar::new(node, rect, clip, (content, view, off), horizontal);
                        bar.look = st.bar_styles.get(&node).copied().unwrap_or_default();
                        Some(bar)
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        // Ichkilar (kichikroq) ustida chiziladi va birinchi ushlanadi.
        bars.sort_by(|a, b| b.track_h.total_cmp(&a.track_h));
        let active = st.scrollbar_drag.map(|d| d.0).or(st.scrollbar_hover);
        for bar in &bars {
            bar.paint(&mut canvas, k, active == Some(bar.node));
        }
        st.scrollbars = bars;
        if let Some(pop) = &st.popup {
            let option = options_of(&st.dom, pop.select).first().copied();
            let style = style_chain(&builder, option.unwrap_or(pop.select));
            let accent = style
                .vars
                .get("--nur-primary")
                .and_then(|v| style::parse_color(&style::substitute(v, &style.vars), style.color))
                .unwrap_or(Color::rgb(0x63, 0x66, 0xf1));
            render::paint_popup(
                &mut canvas,
                fonts,
                k,
                &render::Popup {
                    panel: pop.panel,
                    item_h: pop.item_h,
                    items: &pop.items,
                    current: pop.current,
                    hover: pop.hover,
                    disabled: &pop.disabled,
                    hints: &pop.hints,
                    style: &style,
                    accent,
                    dark: st.dark,
                },
            );
        }
        if st
            .calendar
            .as_ref()
            .is_some_and(|c| st.focus != Some(c.field) || !hits.iter().any(|h| h.node == c.field))
        {
            st.calendar = None;
        }
        if let Some(cal) = &st.calendar {
            let style = style_chain(&builder, cal.field);
            let accent = style
                .vars
                .get("--nur-primary")
                .and_then(|v| style::parse_color(&style::substitute(v, &style.vars), style.color))
                .unwrap_or(Color::rgb(0x63, 0x66, 0xf1));
            render::paint_calendar(&mut canvas, fonts, k, cal, &style, accent, st.dark);
        }
        if let Some((node, _, true)) = st.tooltip {
            let text = st.dom.attr(node, "title").unwrap_or("").trim().to_string();
            let anchor = ancestors(&st.dom, node)
                .into_iter()
                .find_map(|n| hits.iter().rev().find(|h| h.node == n).map(|h| h.rect));
            if let Some(anchor) = anchor {
                render::paint_tooltip(&mut canvas, fonts, k, &text, anchor, st.dark);
            }
        }
        if std::env::var("NUR_DEBUG").is_ok() {
            eprintln!(
                "  uslub {:?}, layout {:?}, chizish {:?}",
                t1 - t0,
                t2 - t1,
                t2.elapsed()
            );
        }
        st.hits = hits;
        st.dirty = false;
        st.animating = animating;
        if let Some(m) = new_containers {
            st.containers = m;
            st.containers_changed = true;
        }
        canvas
    }

    // ───────────────────────── Kiritish ─────────────────────────

    /// Nuqta ostidagi eng ustki element (inert qismlar hisobga olinmaydi).
    /// `node` `ancestor` ning ichidami (yoki o'zimi).
    pub fn is_inside(&self, node: NodeId, ancestor: NodeId) -> bool {
        ancestors(&self.st.borrow().dom, node).contains(&ancestor)
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<NodeId> {
        self.hit_with_cursor(x, y).map(|h| h.0)
    }

    fn hit_with_cursor(&self, x: f32, y: f32) -> Option<(NodeId, style::Cursor)> {
        let st = self.st.borrow();
        let (px, py) = ((x * st.k) as i32, (y * st.k) as i32);
        st.hits.iter().rev().find_map(|h| {
            let inside = x >= h.rect.x
                && y >= h.rect.y
                && x < h.rect.x + h.rect.w
                && y < h.rect.y + h.rect.h;
            let clipped = px >= h.clip.x0 && py >= h.clip.y0 && px < h.clip.x1 && py < h.clip.y1;
            (inside && clipped && !is_inert(&st.dom, h.node)).then_some((h.node, h.cursor))
        })
    }

    /// Sichqoncha kursori shakli (oxirgi `pointer_move` joyida).
    pub fn cursor(&self) -> style::Cursor {
        self.st.borrow().cursor
    }

    pub fn pointer_move(&self, x: f32, y: f32) {
        {
            let mut st = self.st.borrow_mut();
            if let Some(cal) = &mut st.calendar {
                let part = cal.hit(x, y);
                let inside = cal.contains(x, y);
                if part != cal.hover {
                    cal.hover = part;
                    st.dirty = true;
                }
                if inside {
                    st.cursor = if part.is_some() {
                        style::Cursor::Pointer
                    } else {
                        style::Cursor::Default
                    };
                    return;
                }
            }
        }
        {
            let mut st = self.st.borrow_mut();
            if let Some(pop) = &mut st.popup {
                let h = pop.item_at(x, y);
                if h != pop.hover {
                    pop.hover = h;
                    st.dirty = true;
                }
                st.cursor = if h.is_some() {
                    style::Cursor::Pointer
                } else {
                    style::Cursor::Default
                };
                return;
            }
        }
        let dragging = self.st.borrow().range_drag;
        if let Some(r) = dragging {
            self.range_to_x(r, x);
            return;
        }
        {
            let mut st = self.st.borrow_mut();
            if let Some((node, y0, h0, extra)) = st.resize_drag {
                let h = (h0 + y - y0).max(extra + 20.0) - extra;
                if let Kind::Element { styles, .. } = &mut st.dom.node_mut(node).kind {
                    styles.insert("height".into(), format!("{}px", h.round()));
                }
                st.dirty = true;
                return;
            }
        }
        // Aylantirish chizig'i: sudrash va ustiga kelish.
        {
            let mut st = self.st.borrow_mut();
            if let Some((node, horizontal, m0, off0, ratio)) = st.scrollbar_drag {
                let st = &mut *st;
                let m = if horizontal { x } else { y };
                let (extents, offsets) = if horizontal {
                    (&st.extents_x, &mut st.scroll_x)
                } else {
                    st.scroll_goal.remove(&node);
                    (&st.extents, &mut st.scroll)
                };
                let max = extents.get(&node).map_or(0.0, |(c, v)| (c - v).max(0.0));
                offsets.insert(node, (off0 + (m - m0) * ratio).clamp(0.0, max));
                st.dirty = true;
                return;
            }
            let over = st
                .scrollbars
                .iter()
                .rev()
                .find(|b| b.hit_track(x, y))
                .map(|b| b.node);
            if over != st.scrollbar_hover {
                st.scrollbar_hover = over;
                st.dirty = true;
            }
            if over.is_some() {
                st.cursor = style::Cursor::Default;
                if st.tooltip.take().is_some_and(|t| t.2) {
                    st.dirty = true;
                }
                if !st.hover.is_empty() {
                    st.hover.clear();
                }
                return;
            }
        }
        if self.drag_select(x, y) {
            return;
        }
        let found = self.hit_with_cursor(x, y);
        let target = found.map(|h| h.0);
        self.update_tip(target);
        let capture = {
            let mut st = self.st.borrow_mut();
            st.cursor = found.map_or(style::Cursor::Default, |h| h.1);
            if grip_at(&st, x, y).is_some() {
                st.cursor = style::Cursor::NsResize;
            }
            if st.cursor == style::Cursor::Default && over_frag(&st.frags, x, y).is_some() {
                st.cursor = style::Cursor::Text;
            }
            let chain = target.map(|t| ancestors(&st.dom, t)).unwrap_or_default();
            if chain != st.hover {
                st.hover = chain;
                st.dirty = true;
            }
            st.capture
        };
        if let Some(el) = capture {
            self.pointer_event(el, "pointermove", target);
        }
    }

    pub fn pointer_leave(&self) {
        self.hide_tip(false);
        let mut st = self.st.borrow_mut();
        if st.scrollbar_hover.take().is_some() {
            st.dirty = true;
        }
        if !st.hover.is_empty() {
            st.hover.clear();
            st.dirty = true;
        }
    }

    pub fn pointer_down(&self, x: f32, y: f32) {
        self.hide_tip(true);
        self.stop_fling();
        if self.calendar_pointer(x, y) {
            return;
        }
        {
            // Ochiq ro'yxat: tashqarida bosish uni yopadi (bosish sahifaga o'tmaydi).
            let mut st = self.st.borrow_mut();
            if let Some(pop) = &st.popup {
                if !pop.contains(x, y) {
                    st.popup = None;
                    st.dirty = true;
                    st.pressed = None;
                }
                return;
            }
        }
        // Textarea burchagidagi tutqich: balandlikni sudrab o'zgartirish.
        {
            let mut st = self.st.borrow_mut();
            if let Some((node, rect, extra)) = grip_at(&st, x, y) {
                st.resize_drag = Some((node, y, rect.h, extra));
                st.cursor = style::Cursor::NsResize;
                return;
            }
        }
        // Aylantirish chizig'i: tutqichni sudrash yoki trekni bosish (sahifalab).
        {
            let mut st = self.st.borrow_mut();
            let bar = st
                .scrollbars
                .iter()
                .rev()
                .find(|b| b.hit_track(x, y))
                .copied();
            if let Some(bar) = bar {
                let m = bar.along(x, y);
                let offsets = if bar.horizontal {
                    &mut st.scroll_x
                } else {
                    &mut st.scroll
                };
                let off = offsets.get(&bar.node).copied().unwrap_or(0.0);
                if bar.hit_thumb(m) {
                    st.scrollbar_drag = Some((bar.node, bar.horizontal, m, off, bar.ratio()));
                } else {
                    let step = bar.view * 0.9 * if m < bar.thumb_y { -1.0 } else { 1.0 };
                    let max = bar.content - bar.view;
                    offsets.insert(bar.node, (off + step).clamp(0.0, max));
                }
                st.dirty = true;
                return;
            }
        }
        let target = self.hit(x, y);
        {
            let mut st = self.st.borrow_mut();
            st.active = target;
            st.pressed = target;
            st.dirty = true;
        }
        self.begin_doc_select(x, y);
        let Some(target) = target else {
            self.set_focus(None, false);
            return;
        };
        // Fokus: bosilgan joydagi eng yaqin fokuslanadigan element.
        let focusable = {
            let st = self.st.borrow();
            st.dom.closest(target, |n| st.dom.is_focusable(n))
        };
        self.set_focus(focusable, false);
        if let Some(f) = focusable
            && self.is_date(f)
        {
            self.open_calendar(f);
        }
        // Slayder: bosilgan joyga o'tadi va sudrash boshlanadi.
        let is_range = {
            let st = self.st.borrow();
            st.dom.tag(target) == "input"
                && st.dom.attr(target, "type") == Some("range")
                && !st.dom.flag(target, "disabled")
        };
        if is_range {
            self.st.borrow_mut().range_drag = Some(target);
            self.range_to_x(target, x);
            return;
        }
        // Matn maydonida bosilgan joyga eng yaqin belgi chegarasiga kursor;
        // sudrash belgilaydi, ikki marta bosish — so'zni, uch marta — hammasini.
        if let Some(field) = focusable
            && let Some(caret) = self.stop_at(field, x, y)
        {
            let mut st = self.st.borrow_mut();
            let now = st.now;
            let count = match st.text_click {
                Some((n, t, c)) if n == field && now - t < 450 => c % 3 + 1,
                _ => 1,
            };
            st.text_click = Some((field, now, count));
            let chars: Vec<char> = st.dom.prop(field, "value").unwrap_or("").chars().collect();
            let (anchor, caret) = match count {
                2 => {
                    // Belgi turi: bo'shliq, so'z (harf/raqam, `_`, `'`) yoki boshqa.
                    let class = |c: char| {
                        if c.is_whitespace() {
                            0
                        } else if c.is_alphanumeric() || c == '_' || c == '\'' {
                            1
                        } else {
                            2
                        }
                    };
                    let kind = chars
                        .get(caret)
                        .or(caret.checked_sub(1).and_then(|i| chars.get(i)))
                        .map(|c| class(*c));
                    let same = |c: &char| kind == Some(class(*c));
                    let mut a = caret;
                    while a > 0 && same(&chars[a - 1]) {
                        a -= 1;
                    }
                    let mut z = caret;
                    while z < chars.len() && same(&chars[z]) {
                        z += 1;
                    }
                    (a, z)
                }
                3 => (0, chars.len()),
                // Shift+bosish: belgilash eski joydan bosilgan joygacha kengayadi.
                _ if st.shift => (st.anchor.or(st.caret).unwrap_or(chars.len()), caret),
                _ => (caret, caret),
            };
            st.anchor = Some(anchor);
            st.caret = Some(caret);
            st.text_drag = count == 1;
        }
        // Sudrash: dastakdan boshlansa, tinglovchi element "ushlaydi" (pointer capture).
        let (handle, listeners) = {
            let st = self.st.borrow();
            let handle = st
                .dom
                .closest(target, |n| st.dom.attr(n, "data-drag-handle").is_some());
            let listeners: Vec<NodeId> = ancestors(&st.dom, target)
                .into_iter()
                .filter(|n| {
                    st.dom
                        .node(*n)
                        .listeners
                        .iter()
                        .any(|(e, _)| e == "pointerdown")
                })
                .collect();
            (handle, listeners)
        };
        if let Some(handle) = handle {
            for el in listeners {
                let inside = self.st.borrow().dom.is_ancestor(el, handle);
                if inside {
                    self.st.borrow_mut().capture = Some(el);
                    self.pointer_event(el, "pointerdown", Some(target));
                }
            }
        }
    }

    pub fn pointer_up(&self, x: f32, y: f32) {
        if self.st.borrow_mut().resize_drag.take().is_some() {
            return;
        }
        if self.st.borrow_mut().scrollbar_drag.take().is_some() {
            self.st.borrow_mut().dirty = true;
            return;
        }
        {
            let mut st = self.st.borrow_mut();
            st.text_drag = false;
            st.autoscroll = None;
            // Bo'sh (bir nuqtali) belgilash qoladi — Shift+bosish undan kengaytiradi.
            st.doc_drag = false;
        }
        let dragged = self.st.borrow_mut().range_drag.take();
        if let Some(r) = dragged {
            {
                let mut st = self.st.borrow_mut();
                st.active = None;
                st.pressed = None;
                st.dirty = true;
            }
            let value = self.value_of(r);
            self.fire(
                r,
                "change",
                Event {
                    value,
                    ..Event::default()
                },
            );
            return;
        }
        let chosen = {
            let st = self.st.borrow();
            st.popup.as_ref().map(|p| p.item_at(x, y))
        };
        if let Some(chosen) = chosen {
            if let Some(i) = chosen {
                self.choose(i);
            }
            return;
        }
        if self.st.borrow().pressed.is_none() && self.st.borrow().capture.is_none() {
            // Popup'ni yopgan bosish — hech narsa qilmaydi.
            let mut st = self.st.borrow_mut();
            st.active = None;
            st.dirty = true;
            return;
        }
        let target = self.hit(x, y);
        let (pressed, capture) = {
            let mut st = self.st.borrow_mut();
            st.active = None;
            st.dirty = true;
            (st.pressed.take(), st.capture.take())
        };
        if let Some(el) = capture {
            self.pointer_event(el, "pointerup", target);
            return;
        }
        let (Some(down), Some(up)) = (pressed, target) else {
            return;
        };
        // Bosish: tugma bosilgan va qo'yilgan joylarning umumiy ajdodiga.
        let common = {
            let st = self.st.borrow();
            ancestors(&st.dom, up)
                .into_iter()
                .find(|a| st.dom.is_ancestor(*a, down))
        };
        if let Some(t) = common {
            self.activate(t);
        }
    }

    pub fn wheel(&self, x: f32, y: f32, dy: f32) {
        self.hide_tip(false);
        if self.st.borrow_mut().calendar.take().is_some() {
            self.st.borrow_mut().dirty = true;
            return;
        }
        let target = self.hit(x, y);
        let mut st = self.st.borrow_mut();
        if st.popup.take().is_some() {
            st.dirty = true;
            return;
        }
        // Aylantirish zanjiri: chetiga yetgan aylanuvchi siljishni otasiga
        // uzatadi (`overscroll-behavior: contain` bo'lsa — to'xtaydi).
        let chain: Vec<NodeId> = target
            .map(|t| ancestors(&st.dom, t))
            .unwrap_or_default()
            .into_iter()
            .filter(|n| {
                st.extents
                    .get(n)
                    .is_some_and(|(c, v)| *c > *v + 0.5 && *n != st.html)
            })
            .collect();
        let mut node = st.html;
        for n in chain {
            let max = st.extents.get(&n).map_or(0.0, |(c, v)| (c - v).max(0.0));
            let pos = st
                .scroll_goal
                .get(&n)
                .or(st.scroll.get(&n))
                .copied()
                .unwrap_or(0.0);
            let room = if dy > 0.0 { pos < max - 0.5 } else { pos > 0.5 };
            if room || st.overscroll_stop.contains(&n) {
                node = n;
                break;
            }
        }
        drop(st);
        self.scroll_node(node, dy, None);
    }

    /// `(x, y)` ostidagi vertikal aylanuvchi element (bo'lmasa — hujjat).
    fn scroll_target(&self, x: f32, y: f32) -> NodeId {
        let target = self.hit(x, y);
        let st = self.st.borrow();
        target
            .and_then(|t| {
                ancestors(&st.dom, t).into_iter().find(|n| {
                    st.extents
                        .get(n)
                        .is_some_and(|(c, v)| *c > *v + 0.5 && *n != st.html)
                })
            })
            .unwrap_or(st.html)
    }

    /// Touchpad (barmoq bilan): siljish darhol, silliqlashsiz qo'llanadi; davom
    /// etayotgan inersiya to'xtaydi.
    pub fn pan(&self, x: f32, y: f32, dx: f32, dy: f32) {
        self.hide_tip(false);
        self.stop_fling();
        if dy != 0.0 {
            let node = self.scroll_target(x, y);
            let mut st = self.st.borrow_mut();
            let max = st.extents.get(&node).map_or(0.0, |(c, v)| (c - v).max(0.0));
            let off = st
                .scroll_goal
                .remove(&node)
                .unwrap_or_else(|| st.scroll.get(&node).copied().unwrap_or(0.0));
            st.scroll.insert(node, (off + dy).clamp(0.0, max));
            st.dirty = true;
        }
        if dx != 0.0 {
            self.wheel_x(x, y, dx);
        }
    }

    /// Barmoqlar touchpad'dan uzilganda: `vy` (px/ms) tezlikda inersiya bilan davom
    /// etadi va sekinlashib to'xtaydi (tezlik e^(−t/325 ms) bo'yicha kamayadi).
    pub fn fling(&self, x: f32, y: f32, vy: f32) {
        const TAU: f32 = 325.0;
        if vy.abs() < 0.1 || !self.st.borrow().smooth_scroll {
            return;
        }
        let node = self.scroll_target(x, y);
        let mut st = self.st.borrow_mut();
        let max = st.extents.get(&node).map_or(0.0, |(c, v)| (c - v).max(0.0));
        let off = st.scroll.get(&node).copied().unwrap_or(0.0);
        let mut goal = (off + vy * TAU).clamp(0.0, max);
        if let Some((ys, _, m)) = st.snaps.get(&node) {
            let view = st.extents.get(&node).map_or(0.0, |e| e.1);
            goal = snap_point(ys, off, goal, 0.0, *m, view).clamp(0.0, max);
        }
        if (goal - off).abs() < 0.5 {
            return;
        }
        if st.scroll_goal.is_empty() {
            st.scroll_step_at = st.now;
        }
        st.scroll_goal.insert(node, goal);
        st.fling_tau.insert(node, TAU);
        st.dirty = true;
    }

    /// Inersiyani joyida to'xtatadi (bosish, yangi touchpad harakati).
    fn stop_fling(&self) {
        let mut st = self.st.borrow_mut();
        let nodes: Vec<NodeId> = st.fling_tau.drain().map(|(n, _)| n).collect();
        for n in nodes {
            st.scroll_goal.remove(&n);
        }
    }

    /// Gorizontal aylantirish (Shift + g'ildirak, touchpad): `overflow-x: auto`
    /// bo'lgan eng yaqin ota-element `dx` ga suriladi.
    pub fn wheel_x(&self, x: f32, y: f32, dx: f32) {
        self.hide_tip(false);
        let target = self.hit(x, y);
        let mut st = self.st.borrow_mut();
        let Some(node) = target.and_then(|t| {
            ancestors(&st.dom, t)
                .into_iter()
                .find(|n| st.extents_x.get(n).is_some_and(|(c, v)| *c > *v + 0.5))
        }) else {
            return;
        };
        let max = st
            .extents_x
            .get(&node)
            .map_or(0.0, |(c, v)| (c - v).max(0.0));
        let off = st.scroll_x.get(&node).copied().unwrap_or(0.0);
        let mut next = (off + dx).clamp(0.0, max);
        if let Some((_, xs, m)) = st.snaps.get(&node) {
            let view = st.extents_x.get(&node).map_or(0.0, |e| e.1);
            next = snap_point(xs, off, next, dx.signum(), *m, view).clamp(0.0, max);
        }
        if (next - off).abs() > 0.01 {
            st.scroll_x.insert(node, next);
            st.dirty = true;
        }
    }

    /// Gorizontal siljish (testlar uchun).
    pub fn scroll_x_of(&self, node: NodeId) -> f32 {
        self.st.borrow().scroll_x.get(&node).copied().unwrap_or(0.0)
    }

    /// Elementni `dy` ga yoki (`to` berilsa) aniq siljishga aylantiradi.
    fn scroll_node(&self, node: NodeId, dy: f32, to: Option<f32>) {
        let mut st = self.st.borrow_mut();
        if st.fling_tau.remove(&node).is_some() {
            // Inersiya to'xtaydi: yangi harakat joriy joydan boshlanadi.
            st.scroll_goal.remove(&node);
        }
        let max = st.extents.get(&node).map_or(0.0, |(c, v)| (c - v).max(0.0));
        let off = st.scroll.get(&node).copied().unwrap_or(0.0);
        // `scroll-snap`: maqsad eng yaqin (yoki keyingi) snap nuqtasiga tortiladi.
        let view = st.extents.get(&node).map_or(0.0, |e| e.1);
        let snaps = st.snaps.get(&node).cloned();
        let snapped = |from: f32, target: f32| match &snaps {
            Some((ys, _, m)) if to.is_none() => snap_point(ys, from, target, dy.signum(), *m, view),
            _ => target,
        };
        if st.smooth_scroll {
            if st.scroll_goal.is_empty() {
                st.scroll_step_at = st.now;
            }
            let from = st.scroll_goal.get(&node).copied().unwrap_or(off);
            let goal = to
                .unwrap_or_else(|| snapped(from, from + dy))
                .clamp(0.0, max);
            if (goal - off).abs() < 0.5 {
                st.scroll_goal.remove(&node);
            } else {
                st.scroll_goal.insert(node, goal);
            }
        } else {
            let next = to.unwrap_or_else(|| snapped(off, off + dy)).clamp(0.0, max);
            st.scroll.insert(node, next);
        }
        st.dirty = true;
    }

    /// Element tugmalarni o'zi ishlatadimi (`keydown` tinglovchisi bor) — unda
    /// strelkalar/Home/End sahifani aylantirmaydi (masalan, yorliqlar, tartiblash).
    fn handles_keys(&self, target: NodeId) -> bool {
        let st = self.st.borrow();
        target != st.body
            && st
                .dom
                .node(target)
                .listeners
                .iter()
                .any(|(e, _)| e == "keydown")
    }

    /// Klaviatura bilan aylantirish: fokusdagi elementning aylanuvchi ota-elementi
    /// (bo'lmasa — hujjat).
    fn scroll_key(&self, dy: f32, to: Option<f32>) {
        let node = {
            let st = self.st.borrow();
            st.focus
                .and_then(|f| {
                    ancestors(&st.dom, f).into_iter().find(|n| {
                        *n != st.html && st.extents.get(n).is_some_and(|(c, v)| *c > *v + 0.5)
                    })
                })
                .unwrap_or(st.html)
        };
        self.scroll_node(node, dy, to);
    }

    /// Silliq aylantirish: siljishlarni maqsadga yaqinlashtiradi (eksponensial).
    fn step_scroll(st: &mut St) {
        if st.scroll_goal.is_empty() {
            return;
        }
        let dt = st.now.saturating_sub(st.scroll_step_at).min(100) as f32;
        st.scroll_step_at = st.now;
        let goals: Vec<(NodeId, f32)> = st.scroll_goal.iter().map(|(n, g)| (*n, *g)).collect();
        for (node, goal) in goals {
            let tau = st.fling_tau.get(&node).copied().unwrap_or(55.0);
            let keep = (-dt / tau).exp();
            // Kontent qisqargan bo'lsa, maqsad ham chegaraga tushadi.
            let max = st
                .extents
                .get(&node)
                .map_or(goal, |(c, v)| (c - v).max(0.0));
            let goal = goal.min(max);
            let off = st.scroll.get(&node).copied().unwrap_or(0.0);
            let mut next = goal + (off - goal) * keep;
            if (next - goal).abs() < 0.5 {
                next = goal;
                st.scroll_goal.remove(&node);
                st.fling_tau.remove(&node);
            }
            st.scroll.insert(node, next);
        }
    }

    /// Bosish + brauzerning standart harakati (label → boshqaruv elementi, checkbox).
    fn activate(&self, target: NodeId) {
        let (disabled, control, dbl) = {
            let mut st = self.st.borrow_mut();
            let dom = &st.dom;
            let disabled = dom
                .closest(target, |n| {
                    matches!(dom.tag(n), "button" | "input" | "select" | "textarea")
                })
                .is_some_and(|n| dom.flag(n, "disabled"));
            let control = if matches!(dom.tag(target), "input" | "select" | "textarea") {
                Some(target)
            } else {
                dom.closest(target, |n| dom.tag(n) == "label")
                    .and_then(|label| {
                        let mut all = Vec::new();
                        dom.walk(label, &mut all);
                        all.into_iter()
                            .find(|n| matches!(dom.tag(*n), "input" | "select" | "textarea"))
                    })
            };
            let now = st.now;
            let dbl = matches!(st.last_click, Some((t, at)) if t == target && now - at < 450);
            st.last_click = Some((target, now));
            (disabled, control, dbl)
        };
        if disabled {
            return;
        }
        self.fire(target, "click", Event::default());
        if dbl {
            self.fire(target, "dblclick", Event::default());
        }
        self.follow_link(target);
        self.toggle_details(target);
        self.toggle_popover(target);
        let Some(control) = control else { return };
        let (ty, tag, disabled) = {
            let st = self.st.borrow();
            (
                st.dom.attr(control, "type").unwrap_or("text").to_owned(),
                st.dom.tag(control).to_owned(),
                st.dom.flag(control, "disabled"),
            )
        };
        if disabled {
            return;
        }
        if tag == "input" && (ty == "checkbox" || ty == "radio") {
            if control != target {
                self.fire(control, "click", Event::default());
            }
            self.toggle(control);
        } else if tag == "select" {
            self.open_popup(control);
        } else if control != target {
            self.set_focus(Some(control), false);
        }
    }

    fn toggle(&self, control: NodeId) {
        let checked = {
            let mut st = self.st.borrow_mut();
            let now = st.dom.prop(control, "checked") != Some("true");
            if let Kind::Element { props, .. } = &mut st.dom.node_mut(control).kind {
                props.insert("checked".into(), now.to_string());
            }
            st.dirty = true;
            now
        };
        let e = Event {
            checked,
            ..Event::default()
        };
        self.fire(control, "input", e.clone());
        self.fire(control, "change", e);
    }

    /// `<select>`: keyingi/oldingi variant (prototipda ochiladigan ro'yxat o'rniga).
    fn select_step(&self, select: NodeId, delta: i32) {
        let index = {
            let st = self.st.borrow();
            let mut all = Vec::new();
            st.dom.walk(select, &mut all);
            let options: Vec<NodeId> = all
                .into_iter()
                .filter(|n| st.dom.tag(*n) == "option")
                .collect();
            if options.is_empty() {
                return;
            }
            let cur = options
                .iter()
                .position(|o| st.dom.prop(*o, "selected") == Some("true"))
                .unwrap_or(0) as i32;
            (cur + delta).rem_euclid(options.len() as i32)
        };
        self.fire(
            select,
            "change",
            Event {
                value: index.to_string(),
                ..Event::default()
            },
        );
        self.st.borrow_mut().dirty = true;
    }

    /// `<select>` ro'yxatini ochadi: element ostida (joy bo'lmasa — ustida).
    fn open_popup(&self, select: NodeId) {
        let mut st = self.st.borrow_mut();
        let options = options_of(&st.dom, select);
        let Some(anchor) = st.hits.iter().find(|h| h.node == select).map(|h| h.rect) else {
            return;
        };
        if options.is_empty() {
            return;
        }
        let items: Vec<String> = options.iter().map(|o| st.dom.text_content(*o)).collect();
        let current = options
            .iter()
            .position(|o| st.dom.prop(*o, "selected") == Some("true"))
            .unwrap_or(0);
        let (vw, vh) = st.viewport;
        let item_h = 40.0;
        let h = (items.len() as f32 * item_h + 2.0 * render::POPUP_PAD).min(vh - 16.0);
        let w = anchor.w.max(160.0).min(vw - 16.0);
        let below = anchor.y + anchor.h + 6.0;
        let above = anchor.y - 6.0 - h;
        let y = if below + h <= vh - 8.0 {
            below
        } else if above >= 8.0 {
            above
        } else {
            (vh - 8.0 - h).max(8.0)
        };
        let x = anchor.x.min(vw - 8.0 - w).max(8.0);
        st.popup = Some(PopupState {
            select,
            menu: false,
            disabled: Vec::new(),
            hints: Vec::new(),
            keys: Vec::new(),
            items,
            current,
            hover: Some(current),
            panel: Rect { x, y, w, h },
            item_h,
        });
        st.dirty = true;
    }

    /// Ro'yxatdan variant tanlandi: yopiladi, qiymat o'zgargan bo'lsa `change`.
    fn choose(&self, index: usize) {
        let Some(pop) = self.st.borrow_mut().popup.take() else {
            return;
        };
        if pop.menu {
            if pop.disabled.get(index).copied().unwrap_or(true) {
                self.st.borrow_mut().popup = Some(pop);
                return;
            }
            let body = {
                let mut st = self.st.borrow_mut();
                st.dirty = true;
                st.body
            };
            if pop.select != body {
                self.set_focus(Some(pop.select), false);
            }
            self.key(pop.keys[index], None, false, true);
            return;
        }
        self.st.borrow_mut().dirty = true;
        self.set_focus(Some(pop.select), false);
        if index != pop.current {
            self.fire(
                pop.select,
                "change",
                Event {
                    value: index.to_string(),
                    ..Event::default()
                },
            );
        }
    }

    /// Ochiq ro'yxat bo'lsa, tugmalar unga tegishli. `true` — tugma ishlatildi.
    fn popup_key(&self, key: &str) -> bool {
        let mut st = self.st.borrow_mut();
        let Some(pop) = &mut st.popup else {
            return false;
        };
        let n = pop.items.len();
        let cur = pop.hover.unwrap_or(pop.current);
        let start = pop.hover.is_none() && pop.menu;
        match key {
            "ArrowDown" if start => pop.hover = Some(0),
            "ArrowUp" if start => pop.hover = Some(n - 1),
            "ArrowDown" => pop.hover = Some((cur + 1).min(n - 1)),
            "ArrowUp" => pop.hover = Some(cur.saturating_sub(1)),
            "Home" => pop.hover = Some(0),
            "End" => pop.hover = Some(n - 1),
            "Enter" | " " if pop.menu && pop.hover.is_none() => return true,
            "Enter" | " " => {
                drop(st);
                self.choose(cur);
                return true;
            }
            "Escape" | "Tab" => {
                st.popup = None;
            }
            // Harf: shu harf bilan boshlanadigan keyingi band (brauzerdagidek).
            k if !pop.menu && k.chars().count() == 1 => {
                let c = k.chars().next().unwrap_or(' ').to_lowercase().next();
                let starts = |i: usize| {
                    pop.items[i]
                        .trim_start()
                        .chars()
                        .next()
                        .and_then(|f| f.to_lowercase().next())
                        == c
                };
                if let Some(i) = (1..=n).map(|d| (cur + d) % n).find(|i| starts(*i)) {
                    pop.hover = Some(i);
                }
            }
            _ => return true,
        }
        st.dirty = true;
        true
    }

    /// Ochiq ro'yxatdagi variantlar (sinovlar uchun).
    pub fn popup_items(&self) -> Option<Vec<String>> {
        self.st.borrow().popup.as_ref().map(|p| p.items.clone())
    }

    /// Ochiq ro'yxatdagi `i`-variant markazi (CSS px).
    pub fn popup_item_center(&self, i: usize) -> Option<(f32, f32)> {
        let st = self.st.borrow();
        let p = st.popup.as_ref()?;
        (i < p.items.len()).then(|| {
            (
                p.panel.x + p.panel.w / 2.0,
                p.panel.y + render::POPUP_PAD + (i as f32 + 0.5) * p.item_h,
            )
        })
    }

    /// Klaviatura: `key` — brauzerdagi nom (`"Enter"`, `"a"`, ...), `text` — kiritiladigan belgi.
    pub fn key(&self, key: &str, text: Option<char>, shift: bool, ctrl: bool) {
        self.hide_tip(true);
        if self.popup_key(key) || self.calendar_key(key, shift) {
            return;
        }
        let (target, value, kind) = {
            let st = self.st.borrow();
            let target = st.focus.unwrap_or(st.body);
            let value = st.dom.prop(target, "value").unwrap_or("").to_owned();
            let kind = match st.dom.tag(target) {
                "input" => st.dom.attr(target, "type").unwrap_or("text").to_owned(),
                "textarea" => "text".to_owned(),
                t => t.to_owned(),
            };
            (target, value, kind)
        };
        self.fire(
            target,
            "keydown",
            Event {
                value: value.clone(),
                key: key.to_owned(),
                ..Event::default()
            },
        );
        let editable = matches!(
            kind.as_str(),
            "text" | "search" | "email" | "password" | "number" | "url" | "tel" | "date"
        );
        if editable && ctrl && matches!(key, "z" | "Z" | "y" | "Y") {
            let redo = matches!(key, "y" | "Y") || shift;
            self.undo(target, &value, redo);
            return;
        }
        if !editable && ctrl && self.doc_key(key) {
            return;
        }
        if key == "Escape" {
            // Sahifadagi belgilash Escape bilan yo'qoladi (keydown baribir yuborildi).
            let closed = {
                let mut st = self.st.borrow_mut();
                if st.doc_sel.take().is_some() {
                    st.dirty = true;
                }
                // Ochiq `auto` popoverlar ham yopiladi.
                let mut all = Vec::new();
                st.dom.walk(st.html, &mut all);
                let open: Vec<NodeId> = all
                    .into_iter()
                    .filter(|n| {
                        st.dom.is_element(*n)
                            && st.dom.attr(*n, "popover").is_some_and(|v| v != "manual")
                            && st.dom.flag(*n, "popover-open")
                    })
                    .collect();
                for p in &open {
                    st.dom.set_flag(*p, "popover-open", false);
                    st.dirty = true;
                }
                open
            };
            for p in closed {
                self.fire(p, "toggle", Event::default());
            }
        }
        if kind == "date" && key == "ArrowDown" && !ctrl {
            self.open_calendar(target);
            return;
        }
        if editable && ctrl && self.clipboard_key(target, &value, &kind, key) {
            return;
        }
        let multiline = self.st.borrow().dom.tag(target) == "textarea";
        if multiline && key == "Enter" && !ctrl {
            self.replace_selection(target, &value, "\n");
            return;
        }
        if kind == "number" && matches!(key, "ArrowUp" | "ArrowDown") && !ctrl {
            self.step_number(target, &value, if key == "ArrowUp" { 1.0 } else { -1.0 });
            return;
        }
        if editable && self.edit_key(target, &value, key, shift, ctrl) {
            return;
        }
        match key {
            "Tab" => self.move_focus(!shift),
            "Enter" | " "
                if matches!(kind.as_str(), "button" | "a" | "summary")
                    || self.role_button(target) =>
            {
                if key == "Enter" || matches!(kind.as_str(), "button" | "summary") {
                    self.activate(target);
                }
            }
            " " if kind == "checkbox" => self.activate(target),
            "Enter" | " " if kind == "select" => self.open_popup(target),
            "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown" | "Home" | "End" | "PageUp"
            | "PageDown"
                if kind == "range" =>
            {
                let (min, max, step, value) = {
                    let st = self.st.borrow();
                    render::range_values(&st.dom, target)
                };
                let big = ((max - min) / 10.0).max(step);
                let next = match key {
                    "ArrowLeft" | "ArrowDown" => value - step,
                    "ArrowRight" | "ArrowUp" => value + step,
                    "PageDown" => value - big,
                    "PageUp" => value + big,
                    "Home" => min,
                    _ => max,
                };
                if self.set_range(target, next) {
                    let value = self.value_of(target);
                    self.fire(
                        target,
                        "change",
                        Event {
                            value,
                            ..Event::default()
                        },
                    );
                }
            }
            "ArrowDown" | "ArrowUp" if kind == "select" => {
                self.select_step(target, if key == "ArrowDown" { 1 } else { -1 });
            }
            "PageDown" | "PageUp" | " " | "ArrowDown" | "ArrowUp" | "Home" | "End"
                if !editable
                    && !matches!(kind.as_str(), "select" | "range")
                    && (key.starts_with("Page") || !self.handles_keys(target)) =>
            {
                let vh = self.st.borrow().viewport.1;
                let page = vh * 0.9;
                match key {
                    "PageDown" => self.scroll_key(page, None),
                    "PageUp" => self.scroll_key(-page, None),
                    " " => self.scroll_key(if shift { -page } else { page }, None),
                    "ArrowDown" => self.scroll_key(40.0, None),
                    "ArrowUp" => self.scroll_key(-40.0, None),
                    "Home" => self.scroll_key(0.0, Some(0.0)),
                    _ => self.scroll_key(0.0, Some(f32::MAX)),
                }
            }
            _ => {
                if editable
                    && !ctrl
                    && let Some(c) = text
                {
                    if kind == "number" && !(c.is_ascii_digit() || "+-.eE".contains(c)) {
                        return;
                    }
                    self.replace_selection(target, &value, &c.to_string());
                }
            }
        }
    }

    /// Slayderni x koordinataga mos qiymatga o'rnatadi.
    fn range_to_x(&self, node: NodeId, x: f32) {
        let (min, max, geom) = {
            let st = self.st.borrow();
            let (min, max, ..) = render::range_values(&st.dom, node);
            let geom = st.ranges.iter().find(|r| r.0 == node).map(|r| (r.1, r.2));
            (min, max, geom)
        };
        let Some((x0, span)) = geom else { return };
        let t = if span > 0.0 {
            ((x - x0) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.set_range(node, min + t * (max - min));
    }

    /// Qiymatni qadamga yaxlitlab o'rnatadi; o'zgargan bo'lsa `input` hodisasi.
    fn set_range(&self, node: NodeId, raw: f32) -> bool {
        let text = {
            let mut st = self.st.borrow_mut();
            let (min, max, step, value) = render::range_values(&st.dom, node);
            let v = (min + ((raw - min) / step).round() * step).clamp(min, max.max(min));
            if (v - value).abs() < step * 1e-3 && st.dom.prop(node, "value").is_some() {
                return false;
            }
            let text = if step.fract() == 0.0 && min.fract() == 0.0 {
                format!("{}", v.round() as i64)
            } else {
                format!("{v}")
            };
            if let Kind::Element { props, .. } = &mut st.dom.node_mut(node).kind {
                props.insert("value".into(), text.clone());
            }
            st.dirty = true;
            text
        };
        self.fire(
            node,
            "input",
            Event {
                value: text,
                ..Event::default()
            },
        );
        true
    }

    /// Matn maydonida x ga eng yaqin belgi chegarasi.
    fn stop_at(&self, field: NodeId, x: f32, y: f32) -> Option<usize> {
        let st = self.st.borrow();
        let (_, stops, lh) = st.text_stops.iter().find(|(n, ..)| *n == field)?;
        // Avval y ga eng yaqin qator, keyin undagi eng yaqin chegara.
        let row = stops.iter().map(|p| p.1).min_by(|a, b| {
            (a + lh / 2.0 - y)
                .abs()
                .total_cmp(&(b + lh / 2.0 - y).abs())
        })?;
        stops
            .iter()
            .enumerate()
            .filter(|(_, p)| (p.1 - row).abs() < 0.5)
            .min_by(|a, b| (a.1.0 - x).abs().total_cmp(&(b.1.0 - x).abs()))
            .map(|(i, _)| i)
    }

    /// Ko'p qatorli maydon: `at` dan bir qator yuqori/pastdagi eng yaqin chegara
    /// (`dir` = -1/1); birinchi/oxirgi qatorda — matn boshi/oxiri.
    fn line_move(&self, field: NodeId, at: usize, dir: f32) -> Option<usize> {
        let (x, y, lh, len) = {
            let st = self.st.borrow();
            let (_, stops, lh) = st.text_stops.iter().find(|(n, ..)| *n == field)?;
            let (x, y) = *stops.get(at)?;
            (x, y, *lh, stops.len() - 1)
        };
        let target = y + dir * lh;
        let exists = {
            let st = self.st.borrow();
            let (_, stops, _) = st.text_stops.iter().find(|(n, ..)| *n == field)?;
            stops.iter().any(|p| (p.1 - target).abs() < 0.5)
        };
        if !exists {
            return Some(if dir < 0.0 { 0 } else { len });
        }
        self.stop_at(field, x, target + lh / 2.0)
    }

    /// Ko'p qatorli maydon: `at` turgan qatorning boshi yoki oxiri.
    fn line_edge(&self, field: NodeId, at: usize, end: bool) -> Option<usize> {
        let st = self.st.borrow();
        let (_, stops, _) = st.text_stops.iter().find(|(n, ..)| *n == field)?;
        let y = stops.get(at)?.1;
        let on_row = (0..stops.len()).filter(|&i| (stops[i].1 - y).abs() < 0.5);
        if end { on_row.max() } else { on_row.min() }
    }

    fn caret_in(&self, len: usize) -> usize {
        self.st.borrow().caret.unwrap_or(len).min(len)
    }

    /// Belgilangan oraliq (`from < to`), bo'lsa.
    fn selection_in(&self, len: usize) -> Option<(usize, usize)> {
        let st = self.st.borrow();
        let c = st.caret.unwrap_or(len).min(len);
        let a = st.anchor?.min(len);
        (a != c).then(|| (a.min(c), a.max(c)))
    }

    /// `<input type=number>`: ↑/↓ — `step` qadami, `min`/`max` chegarasida.
    fn step_number(&self, target: NodeId, value: &str, dir: f64) {
        let (step, min, max) = {
            let st = self.st.borrow();
            let num = |name: &str| {
                st.dom
                    .attr(target, name)
                    .and_then(|v| v.trim().parse::<f64>().ok())
            };
            (
                num("step").filter(|s| *s > 0.0).unwrap_or(1.0),
                num("min"),
                num("max"),
            )
        };
        let base = min.unwrap_or(0.0);
        // Bo'sh maydon 0 (chegaraga qisilgan) deb olinadi, keyin qadam qo'yiladi.
        let v = value.trim().parse::<f64>().ok().unwrap_or_else(|| {
            let v = min.map_or(0.0, |m| m.max(0.0));
            max.map_or(v, |m| v.min(m))
        });
        // Qadam to'riga tushiriladi: 1.5 + ↑ (qadam 1, min yo'q) → 2.
        let k = (v - base) / step;
        // 1.2 / 0.1 = 11.999… — butunga juda yaqin bo'lsa, butun deb olinadi.
        let k = if (k - k.round()).abs() < 1e-9 {
            k.round()
        } else {
            k
        };
        let k = if dir > 0.0 {
            k.floor() + 1.0
        } else {
            k.ceil() - 1.0
        };
        let mut next = base + k * step;
        if let Some(m) = min {
            next = next.max(m);
        }
        if let Some(m) = max {
            next = next.min(m);
        }
        let decimals = step_decimals(step).max(min.map_or(0, step_decimals));
        let text = format!("{next:.decimals$}");
        if text == value {
            return;
        }
        {
            let mut st = self.st.borrow_mut();
            st.anchor = Some(0);
            st.caret = Some(value.chars().count());
        }
        self.replace_selection(target, value, &text);
    }

    /// Belgilangan qismni (yoki kursor o'rnida hech narsani) `insert` bilan almashtiradi.
    fn replace_selection(&self, target: NodeId, value: &str, insert: &str) {
        let mut chars: Vec<char> = value.chars().collect();
        let len = chars.len();
        let at = self.caret_in(len);
        let (from, to) = self.selection_in(len).unwrap_or((at, at));
        // `maxlength`: sig'maydigan qism tashlanadi (brauzerdagidek).
        let limit = {
            let st = self.st.borrow();
            st.dom
                .attr(target, "maxlength")
                .and_then(|n| n.trim().parse::<usize>().ok())
        };
        let clipped: String;
        let insert = match limit {
            Some(n) => {
                let room = n.saturating_sub(len - (to - from));
                clipped = insert.chars().take(room).collect();
                if clipped.is_empty() && from == to {
                    return;
                }
                clipped.as_str()
            }
            None => insert,
        };
        chars.splice(from..to, insert.chars());
        let new: String = chars.into_iter().collect();
        {
            let mut st = self.st.borrow_mut();
            let snap = Snap {
                value: value.to_owned(),
                caret: at,
                anchor: st.anchor,
            };
            let now = st.now;
            // Ketma-ket yozilgan harflar bitta qadam: bo'shliqdan keyin yoki
            // to'xtalishdan (1 s) keyin yangi qadam boshlanadi.
            let typing = insert.chars().count() == 1 && from == to;
            let h = st.edits.entry(target).or_default();
            if h.current.as_deref() != Some(value) {
                // Qiymat dasturdan o'zgargan — eski tarix yaroqsiz.
                h.undo.clear();
                h.redo.clear();
                h.typing = None;
            }
            let joins = typing
                && h.typing
                    .is_some_and(|(end, t)| end == from && now.saturating_sub(t) < 1000)
                && !insert.starts_with(char::is_whitespace);
            if !joins {
                h.undo.push(snap);
                if h.undo.len() > 100 {
                    h.undo.remove(0);
                }
            }
            h.redo.clear();
            h.typing = typing.then_some((from + 1, now));
            h.current = Some(new.clone());
            st.caret = Some(from + insert.chars().count());
            st.anchor = None;
        }
        self.input_value(target, new);
    }

    /// Ctrl+Z (`redo` — Ctrl+Y / Ctrl+Shift+Z): matn maydonining oldingi holati.
    fn undo(&self, target: NodeId, value: &str, redo: bool) {
        let snap = {
            let mut st = self.st.borrow_mut();
            let caret = st.caret.unwrap_or(value.chars().count());
            let anchor = st.anchor;
            let Some(h) = st.edits.get_mut(&target) else {
                return;
            };
            if h.current.as_deref() != Some(value) {
                h.undo.clear();
                h.redo.clear();
                return;
            }
            let (from, to) = if redo {
                (&mut h.redo, &mut h.undo)
            } else {
                (&mut h.undo, &mut h.redo)
            };
            let Some(snap) = from.pop() else { return };
            to.push(Snap {
                value: value.to_owned(),
                caret,
                anchor,
            });
            h.typing = None;
            h.current = Some(snap.value.clone());
            st.caret = Some(snap.caret);
            st.anchor = snap.anchor;
            snap
        };
        self.input_value(target, snap.value);
    }

    /// Ctrl+A/C/X/V. `true` — tugma ishlatildi.
    fn clipboard_key(&self, target: NodeId, value: &str, kind: &str, key: &str) -> bool {
        let len = value.chars().count();
        match key {
            "a" | "A" => {
                let mut st = self.st.borrow_mut();
                st.anchor = Some(0);
                st.caret = Some(len);
                st.dirty = true;
            }
            "c" | "C" | "x" | "X" => {
                // Parolni nusxalab bo'lmaydi (brauzerdagidek).
                let Some((from, to)) = self.selection_in(len).filter(|_| kind != "password") else {
                    return true;
                };
                let text: String = value.chars().skip(from).take(to - from).collect();
                {
                    let mut st = self.st.borrow_mut();
                    st.clipboard = text.clone();
                    st.copied = Some(text);
                }
                if matches!(key, "x" | "X") {
                    self.replace_selection(target, value, "");
                }
            }
            "v" | "V" => {
                let internal = {
                    let mut st = self.st.borrow_mut();
                    if st.system_clipboard {
                        st.paste_request = true;
                        None
                    } else {
                        Some(st.clipboard.clone())
                    }
                };
                if let Some(text) = internal {
                    self.paste_text(&text);
                }
            }
            _ => return false,
        }
        true
    }

    /// Fokusdagi matn maydoniga matn qo'yadi (belgilangan qism o'rniga).
    /// Backend tizim buferidan olgan matnni shu orqali beradi.
    pub fn paste_text(&self, text: &str) {
        let (target, value, multiline) = {
            let st = self.st.borrow();
            let Some(f) = st.focus else { return };
            let tag = st.dom.tag(f);
            let editable = tag == "textarea"
                || (tag == "input"
                    && !matches!(
                        st.dom.attr(f, "type"),
                        Some("checkbox" | "radio" | "range" | "button" | "submit")
                    ));
            if !editable || st.dom.flag(f, "disabled") || st.dom.flag(f, "readonly") {
                return;
            }
            let value = st.dom.prop(f, "value").unwrap_or("").to_owned();
            (f, value, tag == "textarea")
        };
        let text: String = if multiline {
            text.replace("\r\n", "\n")
        } else {
            // Bir qatorli maydon: qator uzilishlari bo'shliqqa aylanadi.
            text.trim_end_matches(['\r', '\n'])
                .chars()
                .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
                .collect()
        };
        self.replace_selection(target, &value, &text);
    }

    /// `<a href>` standart amali: tashqi havola — tizimda ochiladi (backend orqali),
    /// `#id` — o'sha element ko'rinadigan joyga aylantiriladi.
    fn follow_link(&self, target: NodeId) {
        let href = {
            let st = self.st.borrow();
            let dom = &st.dom;
            dom.closest(target, |n| {
                dom.tag(n) == "a" && dom.attr(n, "href").is_some()
            })
            .and_then(|a| dom.attr(a, "href"))
            .map(str::to_owned)
        };
        let Some(href) = href else { return };
        if let Some(id) = href.strip_prefix('#') {
            if let Some(node) = self.find_by_attr("id", id) {
                {
                    let mut st = self.st.borrow_mut();
                    st.target = Some(node);
                    st.dirty = true;
                }
                self.reveal_top(node);
            }
        } else if ["http://", "https://", "mailto:", "tel:"]
            .iter()
            .any(|p| href.to_ascii_lowercase().starts_with(p))
        {
            self.st.borrow_mut().open_urls.push(href);
        }
    }

    /// `popovertarget` tugmasi popoverni ochadi/yopadi; tashqariga bosish
    /// ochiq `auto` popoverlarni yopadi (light dismiss).
    fn toggle_popover(&self, target: NodeId) {
        let mut fired = Vec::new();
        {
            let mut st = self.st.borrow_mut();
            let dom = &st.dom;
            let invoker = dom.closest(target, |n| dom.attr(n, "popovertarget").is_some());
            let pop = invoker.and_then(|b| {
                let id = dom.attr(b, "popovertarget")?.to_owned();
                let action = dom
                    .attr(b, "popovertargetaction")
                    .unwrap_or("toggle")
                    .to_owned();
                let mut all = Vec::new();
                dom.walk(st.html, &mut all);
                let p = all
                    .into_iter()
                    .find(|n| dom.is_element(*n) && dom.attr(*n, "id") == Some(id.as_str()))
                    .filter(|n| dom.attr(*n, "popover").is_some())?;
                Some((p, action))
            });
            // Light dismiss: bosilgan joy popover ichida emas.
            let mut all = Vec::new();
            dom.walk(st.html, &mut all);
            let open: Vec<NodeId> = all
                .into_iter()
                .filter(|n| {
                    dom.is_element(*n)
                        && dom.attr(*n, "popover").is_some_and(|v| v != "manual")
                        && dom.flag(*n, "popover-open")
                })
                .collect();
            let mut changes: Vec<(NodeId, bool)> = Vec::new();
            for p in open {
                let inside = dom.closest(target, |n| n == p).is_some();
                if !inside && pop.as_ref().is_none_or(|(q, _)| *q != p) {
                    changes.push((p, false));
                }
            }
            if let Some((p, action)) = pop {
                let now = dom.flag(p, "popover-open");
                let next = match action.as_str() {
                    "show" => true,
                    "hide" => false,
                    _ => !now,
                };
                if next != now {
                    changes.push((p, next));
                }
            }
            for (p, on) in changes {
                st.dom.set_flag(p, "popover-open", on);
                fired.push(p);
            }
            if !fired.is_empty() {
                st.dirty = true;
            }
        }
        for p in fired {
            self.fire(p, "toggle", Event::default());
        }
    }

    /// `<summary>` bosilsa — uning `<details>` i ochiladi/yopiladi, `toggle` hodisasi.
    fn toggle_details(&self, target: NodeId) {
        let details = {
            let mut st = self.st.borrow_mut();
            let dom = &st.dom;
            let Some(details) = dom
                .closest(target, |n| dom.tag(n) == "summary")
                .and_then(|s| dom.node(s).parent.filter(|p| dom.summary_of(*p) == Some(s)))
                .filter(|p| dom.tag(*p) == "details")
            else {
                return;
            };
            let open = dom.flag(details, "open");
            st.dom.set_flag(details, "open", !open);
            st.dirty = true;
            details
        };
        self.fire(details, "toggle", Event::default());
    }

    /// `#id` havolasi: element yuqorisi eng yaqin aylanuvchi ota (yoki oyna) tepasiga keladi.
    fn reveal_top(&self, node: NodeId) {
        let target = {
            let st = self.st.borrow();
            let rect_of = |n: NodeId| st.hits.iter().rev().find(|h| h.node == n).map(|h| h.rect);
            let Some(r) = rect_of(node) else { return };
            ancestors(&st.dom, node).into_iter().skip(1).find_map(|a| {
                if !st.extents.get(&a).is_some_and(|(c, v)| *c > *v + 0.5) {
                    return None;
                }
                let top = if a == st.html { 0.0 } else { rect_of(a)?.y };
                // `scroll-margin-top` (element) va `scroll-padding-top` (konteyner).
                let margin = st.scroll_insets.get(&node).map_or(0.0, |i| i.0);
                let padding = st.scroll_insets.get(&a).map_or(0.0, |i| i.1);
                Some((a, r.y - top - margin - padding))
            })
        };
        if let Some((a, dy)) = target
            && dy.abs() > 0.5
        {
            self.scroll_node(a, dy, None);
        }
    }

    /// Tashqi havolalar (backend ularni tizim brauzerida ochadi).
    pub fn take_open_urls(&self) -> Vec<String> {
        std::mem::take(&mut self.st.borrow_mut().open_urls)
    }

    /// Nusxalangan (Ctrl+C/X) matn: backend uni tizim buferiga qo'yadi.
    pub fn take_copied(&self) -> Option<String> {
        self.st.borrow_mut().copied.take()
    }

    /// Ctrl+V bosilganmi (tizim buferi yoqilgan bo'lsa).
    pub fn take_paste_request(&self) -> bool {
        std::mem::take(&mut self.st.borrow_mut().paste_request)
    }

    /// Backendda tizim buferi bor: Ctrl+V endi `take_paste_request` orqali so'raladi.
    pub fn set_system_clipboard(&self, on: bool) {
        self.st.borrow_mut().system_clipboard = on;
    }

    /// Ichki bufer matni (sinovlar uchun).
    pub fn clipboard(&self) -> String {
        self.st.borrow().clipboard.clone()
    }

    /// Belgilangan matn (sinovlar uchun).
    /// PRIMARY uchun matn: belgilash tugagan (sudrash emas), bo'sh emas, parol emas.
    pub fn primary_text(&self) -> Option<String> {
        let field = {
            let st = self.st.borrow();
            if st.text_drag || st.doc_drag {
                return None;
            }
            st.focus
                .is_some_and(|f| st.dom.attr(f, "type") != Some("password"))
        };
        field
            .then(|| self.selected_text())
            .flatten()
            .filter(|t| !t.is_empty())
            .or_else(|| self.doc_selection())
    }

    /// O'rta tugma: matn maydoni ustida bo'lsa — fokus va kursor shu joyga, `true`
    /// (keyin PRIMARY matni qo'yiladi). Boshqa joyda hech narsa qilmaydi.
    pub fn middle_click(&self, x: f32, y: f32) -> bool {
        let Some(target) = self.hit(x, y) else {
            return false;
        };
        let field = {
            let st = self.st.borrow();
            st.dom.closest(target, |n| st.dom.is_focusable(n))
        };
        let Some(field) = field else { return false };
        let editable = {
            let st = self.st.borrow();
            matches!(st.dom.tag(field), "input" | "textarea")
                && !st.dom.flag(field, "disabled")
                && !st.dom.flag(field, "readonly")
        };
        let Some(caret) = editable.then(|| self.stop_at(field, x, y)).flatten() else {
            return false;
        };
        self.set_focus(Some(field), false);
        let mut st = self.st.borrow_mut();
        st.anchor = Some(caret);
        st.caret = Some(caret);
        st.dirty = true;
        true
    }

    fn is_date(&self, n: NodeId) -> bool {
        let st = self.st.borrow();
        st.dom.tag(n) == "input"
            && st.dom.attr(n, "type") == Some("date")
            && !st.dom.flag(n, "disabled")
            && !st.dom.flag(n, "readonly")
    }

    /// Sana tanlagichni ochadi (shu maydon uchun ochiq bo'lsa — yopadi).
    fn open_calendar(&self, field: NodeId) {
        let today = Backend::today(self);
        let mut st = self.st.borrow_mut();
        st.dirty = true;
        if st.calendar.take().is_some_and(|c| c.field == field) {
            return;
        }
        let Some(anchor) = st.hits.iter().find(|h| h.node == field).map(|h| h.rect) else {
            return;
        };
        let value = st.dom.prop(field, "value").unwrap_or("").to_owned();
        st.calendar = Some(calendar::Calendar::new(
            field,
            &value,
            &today,
            anchor,
            st.viewport,
        ));
    }

    /// Kalendar ochiq bo'lsa, bosish unga tegishli (tashqarida — yopadi). `true` —
    /// bosish ishlatildi.
    fn calendar_pointer(&self, x: f32, y: f32) -> bool {
        let part = {
            let mut st = self.st.borrow_mut();
            let Some(cal) = &st.calendar else {
                return false;
            };
            if !cal.contains(x, y) {
                st.calendar = None;
                st.dirty = true;
                return true;
            }
            cal.hit(x, y)
        };
        if let Some(part) = part {
            self.calendar_act(part);
        }
        true
    }

    fn calendar_act(&self, part: calendar::Part) {
        use calendar::Part;
        let chosen = {
            let mut st = self.st.borrow_mut();
            st.dirty = true;
            let Some(cal) = &mut st.calendar else { return };
            match part {
                Part::Prev => {
                    cal.shift_month(-1);
                    return;
                }
                Part::Next => {
                    cal.shift_month(1);
                    return;
                }
                Part::Day(d) => Some((cal.year, cal.month, d)),
                Part::Today => Some(cal.today),
                Part::Clear => None,
            }
        };
        let Some(cal) = self.st.borrow_mut().calendar.take() else {
            return;
        };
        let value = chosen.map(calendar::format).unwrap_or_default();
        {
            let mut st = self.st.borrow_mut();
            st.caret = Some(value.chars().count());
            st.anchor = None;
        }
        self.input_value(cal.field, value.clone());
        self.fire(
            cal.field,
            "change",
            Event {
                value,
                ..Event::default()
            },
        );
    }

    /// Ochiq kalendar: strelkalar kunlar/haftalar, PageUp/PageDown oylar, Enter —
    /// tanlash, Escape — yopish. Boshqa tugma kalendarni yopadi va odatdagidek ishlaydi.
    fn calendar_key(&self, key: &str, shift: bool) -> bool {
        let mut st = self.st.borrow_mut();
        let Some(cal) = &mut st.calendar else {
            return false;
        };
        match key {
            "ArrowLeft" => cal.move_cursor(-1),
            "ArrowRight" => cal.move_cursor(1),
            "ArrowUp" => cal.move_cursor(-7),
            "ArrowDown" => cal.move_cursor(7),
            "PageUp" => cal.shift_month(if shift { -12 } else { -1 }),
            "PageDown" => cal.shift_month(if shift { 12 } else { 1 }),
            "Home" => cal.cursor = 1,
            "End" => cal.cursor = cal.days(),
            "Enter" | " " => {
                let d = cal.cursor;
                drop(st);
                self.calendar_act(calendar::Part::Day(d));
                return true;
            }
            "Escape" => st.calendar = None,
            _ => {
                st.calendar = None;
                st.dirty = true;
                return false;
            }
        }
        st.dirty = true;
        true
    }

    /// Ochiq kalendar sarlavhasi (`"Dekabr 2026"`; sinovlar uchun).
    pub fn calendar_title(&self) -> Option<String> {
        self.st.borrow().calendar.as_ref().map(|c| c.title())
    }

    /// Kalendardagi joy markazi (CSS px; sinovlar uchun).
    pub fn calendar_point(&self, part: calendar::Part) -> Option<(f32, f32)> {
        let st = self.st.borrow();
        let r = st.calendar.as_ref()?.part_rect(part);
        Some((r.x + r.w / 2.0, r.y + r.h / 2.0))
    }

    /// Belgilab sudrash (sahifa matni yoki matn maydoni): belgilash oxirini
    /// ko'rsatkichga suradi; chetdan chiqilsa, avtomatik aylantirishni yoqadi.
    /// `true` — sudrash davom etmoqda.
    fn drag_select(&self, x: f32, y: f32) -> bool {
        let (doc, field) = {
            let st = self.st.borrow();
            (st.doc_drag, st.focus.filter(|_| st.text_drag))
        };
        if !doc && field.is_none() {
            self.st.borrow_mut().autoscroll = None;
            return false;
        }
        if doc {
            let at = self.frag_at(x, y, false);
            let mut st = self.st.borrow_mut();
            if let (Some(at), Some((a, head))) = (at, st.doc_sel)
                && head != at
            {
                st.doc_sel = Some((a, at));
                st.dirty = true;
            }
            st.cursor = style::Cursor::Text;
        } else if let Some(field) = field
            && let Some(c) = self.stop_at(field, x, y)
        {
            let mut st = self.st.borrow_mut();
            if st.caret != Some(c) {
                st.caret = Some(c);
                st.dirty = true;
            }
        }
        // Avtomatik aylantirish: chetdan qancha uzoq bo'lsa, shuncha tez.
        let mut st = self.st.borrow_mut();
        let (node, top, bottom) = match field {
            Some(f) if st.extents.get(&f).is_some_and(|(c, v)| *c > *v + 0.5) => {
                match st.hits.iter().find(|h| h.node == f) {
                    Some(h) => (f, h.rect.y, h.rect.y + h.rect.h),
                    None => return true,
                }
            }
            Some(_) => return true,
            None => (st.html, 24.0, st.viewport.1 - 24.0),
        };
        let past = if y < top {
            y - top
        } else if y > bottom {
            y - bottom
        } else {
            0.0
        };
        if past == 0.0 {
            st.autoscroll = None;
        } else {
            let speed = past.clamp(-150.0, 150.0) * 0.02;
            let at = st.autoscroll.map_or(st.now, |a| a.3);
            st.autoscroll = Some((node, speed, (x, y), at));
        }
        true
    }

    /// Avtomatik aylantirish qadami (taymerlar bilan har kadrda).
    fn autoscroll_tick(&self) {
        let pos = {
            let mut st = self.st.borrow_mut();
            let Some((node, speed, pos, at)) = st.autoscroll else {
                return;
            };
            let dt = st.now.saturating_sub(at).min(50) as f32;
            let max = st.extents.get(&node).map_or(0.0, |(c, v)| (c - v).max(0.0));
            let off = st.scroll.get(&node).copied().unwrap_or(0.0);
            st.scroll.insert(node, (off + speed * dt).clamp(0.0, max));
            st.scroll_goal.remove(&node);
            let now = st.now;
            st.autoscroll = Some((node, speed, pos, now));
            st.dirty = true;
            pos
        };
        self.drag_select(pos.0, pos.1);
    }

    /// Sahifa matnini belgilashni boshlaydi (oldingisi tozalanadi). Ikki marta
    /// bosish — so'z, uch marta — paragraf.
    fn begin_doc_select(&self, x: f32, y: f32) {
        let at = self.frag_at(x, y, true);
        let mut st = self.st.borrow_mut();
        if st.shift
            && let (Some((anchor, _)), Some(at)) = (st.doc_sel, at)
        {
            st.doc_sel = Some((anchor, at));
            st.doc_drag = true;
            st.dirty = true;
            return;
        }
        if st.doc_sel.take().is_some() {
            st.dirty = true;
        }
        st.doc_drag = false;
        let Some((i, o)) = at else {
            st.doc_click = None;
            return;
        };
        let now = st.now;
        let count = match st.doc_click {
            Some((t, f, c)) if f == i && now - t < 450 => c % 3 + 1,
            _ => 1,
        };
        st.doc_click = Some((now, i, count));
        let f = &st.frags[i];
        let n = f.stops.len() - 1;
        st.doc_sel = Some(match count {
            2 => {
                let chars: Vec<char> = f.text.chars().collect();
                let word = |c: char| c.is_alphanumeric() || c == '_' || c == '\'';
                let (mut a, mut b) = (o.min(n), o.min(n));
                if a < n && !word(chars[a]) && a > 0 && word(chars[a - 1]) {
                    a -= 1;
                    b -= 1;
                }
                if a < n && word(chars[a]) {
                    while a > 0 && word(chars[a - 1]) {
                        a -= 1;
                    }
                    while b < n && word(chars[b]) {
                        b += 1;
                    }
                }
                ((i, a), (i, b))
            }
            3 => {
                let para = f.para;
                let first = (0..=i)
                    .rev()
                    .take_while(|j| st.frags[*j].para == para)
                    .last();
                let last = (i..st.frags.len())
                    .take_while(|j| st.frags[*j].para == para)
                    .last();
                let (a, z) = (first.unwrap_or(i), last.unwrap_or(i));
                ((a, 0), (z, st.frags[z].stops.len() - 1))
            }
            _ => ((i, o), (i, o)),
        });
        st.doc_drag = count == 1;
        st.dirty = true;
    }

    /// Nuqtaga eng yaqin sahifa matni joyi: (bo'lak, belgi). `strict` — nuqta
    /// bo'lak ustida bo'lishi shart.
    fn frag_at(&self, x: f32, y: f32, strict: bool) -> Option<(usize, usize)> {
        let st = self.st.borrow();
        let i = if strict {
            over_frag(&st.frags, x, y)?
        } else {
            let dist = |f: &render::TextFrag| {
                let dy = (f.y - y).max(y - f.y - f.h).max(0.0);
                let dx = (f.x - x).max(x - f.x - f.w).max(0.0);
                (dy, dx)
            };
            st.frags
                .iter()
                .enumerate()
                .filter(|(_, f)| f.visible && f.selectable)
                .min_by(|a, b| {
                    dist(a.1)
                        .partial_cmp(&dist(b.1))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })?
                .0
        };
        let f = &st.frags[i];
        let o = f
            .stops
            .iter()
            .enumerate()
            .min_by(|a, b| (f.x + a.1 - x).abs().total_cmp(&(f.x + b.1 - x).abs()))?
            .0;
        Some((i, o))
    }

    /// Sahifa matni ustida o'ng tugma: Nusxalash va Hammasini belgilash.
    fn doc_menu(&self, x: f32, y: f32) -> bool {
        let over = self.frag_at(x, y, true);
        let has_text = self.doc_selection().is_some();
        let mut st = self.st.borrow_mut();
        // Belgilashdan tashqaridagi matnda — belgilash tashlanadi.
        let inside = match (st.doc_sel, over) {
            (Some((a, b)), Some(p)) => {
                let (a, b) = if a <= b { (a, b) } else { (b, a) };
                a <= p && p <= b
            }
            _ => false,
        };
        if over.is_some() && !inside && st.doc_sel.take().is_some() {
            st.dirty = true;
        }
        if over.is_none() && st.doc_sel.is_none() {
            return false;
        }
        let (vw, vh) = st.viewport;
        let item_h = 36.0;
        let w = 230.0_f32.min(vw - 16.0);
        let h = 2.0 * item_h + 2.0 * render::POPUP_PAD;
        let px = if x + w <= vw - 8.0 { x } else { x - w };
        let py = if y + h <= vh - 8.0 { y } else { y - h };
        st.popup = Some(PopupState {
            select: st.body,
            menu: true,
            // Belgilashdan tashqaridagi matnda bosilgan bo'lsa, u yuqorida tashlandi.
            disabled: vec![!(has_text && (inside || over.is_none())), false],
            hints: ["Ctrl+C", "Ctrl+A"].map(String::from).to_vec(),
            keys: vec!["c", "a"],
            items: ["Nusxalash", "Hammasini belgilash"]
                .map(String::from)
                .to_vec(),
            current: usize::MAX,
            hover: None,
            panel: Rect {
                x: px.clamp(8.0, (vw - 8.0 - w).max(8.0)),
                y: py.clamp(8.0, (vh - 8.0 - h).max(8.0)),
                w,
                h,
            },
            item_h,
        });
        st.dirty = true;
        true
    }

    /// Belgilangan sahifa matni (qatorlar — bo'shliq, paragraflar — yangi qator bilan).
    pub fn doc_selection(&self) -> Option<String> {
        let st = self.st.borrow();
        let (a, b) = st.doc_sel?;
        let ((a, ao), (z, zo)) = if a <= b { (a, b) } else { (b, a) };
        let mut out = String::new();
        let mut prev: Option<&render::TextFrag> = None;
        for (i, f) in st.frags.iter().enumerate().take(z + 1).skip(a) {
            if !f.selectable {
                continue;
            }
            let n = f.stops.len() - 1;
            let from = if i == a { ao.min(n) } else { 0 };
            let to = if i == z { zo.min(n) } else { n };
            if let Some(p) = prev
                && !out.is_empty()
            {
                if p.para != f.para {
                    out.push('\n');
                } else if p.line != f.line && !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            out.extend(f.text.chars().skip(from).take(to.saturating_sub(from)));
            prev = Some(f);
        }
        let out = out.trim().to_owned();
        (!out.is_empty()).then_some(out)
    }

    /// Fokus matn maydonida emas: Ctrl+C — sahifa belgilashini nusxalash,
    /// Ctrl+A — butun sahifa matnini belgilash.
    fn doc_key(&self, key: &str) -> bool {
        match key {
            "c" | "C" => {
                if let Some(text) = self.doc_selection() {
                    let mut st = self.st.borrow_mut();
                    st.clipboard = text.clone();
                    st.copied = Some(text);
                }
                true
            }
            "a" | "A" => {
                let mut st = self.st.borrow_mut();
                let sel = st.frags.iter().position(|f| f.selectable).zip(
                    st.frags
                        .iter()
                        .rposition(|f| f.selectable)
                        .map(|z| (z, st.frags[z].stops.len() - 1)),
                );
                if let Some((a, z)) = sel {
                    st.doc_sel = Some(((a, 0), z));
                    st.dirty = true;
                }
                true
            }
            _ => false,
        }
    }

    /// O'ng tugma: matn maydonida kontekst menyusi (kesish, nusxalash, qo'yish,
    /// hammasini belgilash). `true` — menyu ochildi.
    pub fn context_menu(&self, x: f32, y: f32) -> bool {
        self.hide_tip(true);
        if self.st.borrow_mut().popup.take().is_some() {
            self.st.borrow_mut().dirty = true;
        }
        let Some(target) = self.hit(x, y) else {
            return false;
        };
        let field = {
            let st = self.st.borrow();
            st.dom
                .closest(target, |n| st.dom.is_focusable(n))
                .filter(|f| matches!(st.dom.tag(*f), "input" | "textarea"))
                .filter(|f| !st.dom.flag(*f, "disabled"))
        };
        let Some(field) = field else {
            return self.doc_menu(x, y);
        };
        let Some(caret) = self.stop_at(field, x, y) else {
            return false;
        };
        if self.st.borrow().focus != Some(field) {
            self.set_focus(Some(field), false);
        }
        let (value, kind, readonly) = {
            let st = self.st.borrow();
            (
                st.dom.prop(field, "value").unwrap_or("").to_owned(),
                st.dom.attr(field, "type").unwrap_or("text").to_owned(),
                st.dom.flag(field, "readonly"),
            )
        };
        let len = value.chars().count();
        // Belgilangan qismdan tashqarida bosilsa — kursor o'sha joyga.
        let inside = self
            .selection_in(len)
            .is_some_and(|(a, b)| caret >= a && caret <= b);
        if !inside {
            let mut st = self.st.borrow_mut();
            st.anchor = Some(caret);
            st.caret = Some(caret);
        }
        let selected = self.selection_in(len).is_some();
        let secret = kind == "password";
        let disabled = vec![
            !selected || secret || readonly,
            !selected || secret,
            readonly,
            len == 0,
        ];
        let mut st = self.st.borrow_mut();
        let (vw, vh) = st.viewport;
        let item_h = 36.0;
        let w = 230.0_f32.min(vw - 16.0);
        let h = MENU_KEYS.len() as f32 * item_h + 2.0 * render::POPUP_PAD;
        let px = if x + w <= vw - 8.0 { x } else { x - w };
        let py = if y + h <= vh - 8.0 { y } else { y - h };
        st.popup = Some(PopupState {
            select: field,
            menu: true,
            disabled,
            hints: ["Ctrl+X", "Ctrl+C", "Ctrl+V", "Ctrl+A"]
                .map(String::from)
                .to_vec(),
            keys: MENU_KEYS.to_vec(),
            items: ["Kesish", "Nusxalash", "Qo'yish", "Hammasini belgilash"]
                .map(String::from)
                .to_vec(),
            current: usize::MAX,
            hover: None,
            panel: Rect {
                x: px.clamp(8.0, (vw - 8.0 - w).max(8.0)),
                y: py.clamp(8.0, (vh - 8.0 - h).max(8.0)),
                w,
                h,
            },
            item_h,
        });
        st.dirty = true;
        true
    }

    pub fn selected_text(&self) -> Option<String> {
        let value = {
            let st = self.st.borrow();
            st.dom.prop(st.focus?, "value").unwrap_or("").to_owned()
        };
        let (from, to) = self.selection_in(value.chars().count())?;
        Some(value.chars().skip(from).take(to - from).collect())
    }

    /// Matn maydonidagi tahrirlash tugmalari. `true` — tugma ishlatildi.
    fn edit_key(&self, target: NodeId, value: &str, key: &str, shift: bool, ctrl: bool) -> bool {
        let chars: Vec<char> = value.chars().collect();
        let len = chars.len();
        let at = self.caret_in(len);
        let selection = self.selection_in(len);
        let multiline = self.st.borrow().dom.tag(target) == "textarea";
        // So'z chegarasi: bo'shliqlarni, keyin so'zni o'tkazib yuboramiz.
        let word_left = |mut i: usize| {
            while i > 0 && chars[i - 1].is_whitespace() {
                i -= 1;
            }
            while i > 0 && !chars[i - 1].is_whitespace() {
                i -= 1;
            }
            i
        };
        let word_right = |mut i: usize| {
            while i < len && chars[i].is_whitespace() {
                i += 1;
            }
            while i < len && !chars[i].is_whitespace() {
                i += 1;
            }
            i
        };
        let moved = match (key, selection) {
            // Belgilash bor, Shift'siz strelka — kursor uning chetiga o'tadi.
            ("ArrowLeft", Some((from, _))) if !shift && !ctrl => Some(from),
            ("ArrowRight", Some((_, to))) if !shift && !ctrl => Some(to),
            ("ArrowLeft", _) if ctrl => Some(word_left(at)),
            ("ArrowRight", _) if ctrl => Some(word_right(at)),
            ("ArrowLeft", _) => Some(at.saturating_sub(1)),
            ("ArrowRight", _) => Some((at + 1).min(len)),
            ("Home" | "End", _) if multiline && !ctrl => self.line_edge(target, at, key == "End"),
            ("ArrowUp" | "ArrowDown", _) if multiline => {
                self.line_move(target, at, if key == "ArrowUp" { -1.0 } else { 1.0 })
            }
            ("Home", _) => Some(0),
            ("End", _) => Some(len),
            _ => None,
        };
        if let Some(to) = moved {
            let mut st = self.st.borrow_mut();
            if shift {
                st.anchor.get_or_insert(at);
            } else {
                st.anchor = None;
            }
            st.caret = Some(to);
            st.dirty = true;
            return true;
        }
        let (from, to) = match (key, selection) {
            ("Backspace" | "Delete", Some(sel)) => sel,
            ("Backspace", _) if ctrl => (word_left(at), at),
            ("Backspace", _) => (at.saturating_sub(1), at),
            ("Delete", _) if ctrl => (at, word_right(at)),
            ("Delete", _) => (at, (at + 1).min(len)),
            _ => return false,
        };
        if from < to {
            let before = {
                let mut st = self.st.borrow_mut();
                let before = (st.caret, st.anchor);
                st.anchor = Some(from);
                st.caret = Some(to);
                before
            };
            self.replace_selection(target, value, "");
            // Bekor qilinganda o'chirishdan oldingi kursor tiklansin.
            if let Some(snap) = self
                .st
                .borrow_mut()
                .edits
                .get_mut(&target)
                .and_then(|h| h.undo.last_mut())
            {
                snap.caret = before.0.unwrap_or(at);
                snap.anchor = before.1;
            }
        }
        true
    }

    /// Fokusdagi matn maydonida kursor o'rni (belgilar soni) — sinovlar uchun.
    pub fn caret(&self) -> Option<usize> {
        let st = self.st.borrow();
        let f = st.focus?;
        let len = st.dom.prop(f, "value").unwrap_or("").chars().count();
        Some(st.caret.unwrap_or(len).min(len))
    }

    /// Bir nechta belgini ketma-ket yozadi (sinovlar uchun qulay).
    pub fn type_text(&self, text: &str) {
        for c in text.chars() {
            self.key(&c.to_string(), Some(c), c.is_uppercase(), false);
        }
    }

    fn role_button(&self, id: NodeId) -> bool {
        let st = self.st.borrow();
        matches!(
            st.dom.attr(id, "role"),
            Some("button" | "tab" | "menuitem" | "switch" | "link")
        )
    }

    fn input_value(&self, target: NodeId, value: String) {
        {
            let mut st = self.st.borrow_mut();
            if let Kind::Element { props, .. } = &mut st.dom.node_mut(target).kind {
                props.insert("value".into(), value.clone());
            }
            st.dirty = true;
        }
        self.fire(
            target,
            "input",
            Event {
                value,
                ..Event::default()
            },
        );
    }

    fn move_focus(&self, forward: bool) {
        let next = {
            let st = self.st.borrow();
            let rendered: std::collections::HashSet<NodeId> =
                st.hits.iter().map(|h| h.node).collect();
            let mut all = Vec::new();
            st.dom.walk(st.html, &mut all);
            let order: Vec<NodeId> = all
                .into_iter()
                .filter(|n| {
                    st.dom.is_focusable(*n) && rendered.contains(n) && !is_inert(&st.dom, *n)
                })
                .collect();
            if order.is_empty() {
                return;
            }
            let pos = st.focus.and_then(|f| order.iter().position(|n| *n == f));
            let i = match (pos, forward) {
                (Some(p), true) => (p + 1) % order.len(),
                (Some(p), false) => (p + order.len() - 1) % order.len(),
                (None, true) => 0,
                (None, false) => order.len() - 1,
            };
            order[i]
        };
        self.set_focus(Some(next), true);
        self.reveal(next);
    }

    /// Elementni ko'rinishga olib keladi: aylanuvchi ota-elementlar (va hujjat)
    /// eng kam siljish bilan suriladi (`scrollIntoView({block: "nearest"})`).
    fn reveal(&self, node: NodeId) {
        const MARGIN: f32 = 8.0;
        let moves = {
            let st = self.st.borrow();
            let rect_of = |n: NodeId| st.hits.iter().rev().find(|h| h.node == n).map(|h| h.rect);
            let Some(r) = rect_of(node) else {
                return;
            };
            let (vw, vh) = st.viewport;
            let mut moves = Vec::new();
            for a in ancestors(&st.dom, node).into_iter().skip(1) {
                let view = if a == st.html {
                    Some(layout::Rect {
                        x: 0.0,
                        y: 0.0,
                        w: vw,
                        h: vh,
                    })
                } else {
                    rect_of(a)
                };
                let Some(v) = view else { continue };
                let nearest = |start: f32, len: f32, v0: f32, vlen: f32| {
                    if start < v0 + MARGIN {
                        start - v0 - MARGIN
                    } else if start + len > v0 + vlen - MARGIN {
                        (start + len - (v0 + vlen - MARGIN)).min(start - v0 - MARGIN)
                    } else {
                        0.0
                    }
                };
                if st.extents.get(&a).is_some_and(|(c, vv)| *c > *vv + 0.5) {
                    let dy = nearest(r.y, r.h, v.y, v.h);
                    if dy.abs() > 0.5 {
                        moves.push((a, false, dy));
                    }
                }
                if st.extents_x.get(&a).is_some_and(|(c, vv)| *c > *vv + 0.5) {
                    let dx = nearest(r.x, r.w, v.x, v.w);
                    if dx.abs() > 0.5 {
                        moves.push((a, true, dx));
                    }
                }
            }
            moves
        };
        for (a, horizontal, d) in moves {
            if horizontal {
                let mut st = self.st.borrow_mut();
                let max = st.extents_x.get(&a).map_or(0.0, |(c, v)| (c - v).max(0.0));
                let off = st.scroll_x.get(&a).copied().unwrap_or(0.0);
                st.scroll_x.insert(a, (off + d).clamp(0.0, max));
                st.dirty = true;
            } else {
                self.scroll_node(a, d, None);
            }
        }
    }

    fn set_focus(&self, node: Option<NodeId>, visible: bool) {
        let old = {
            let mut st = self.st.borrow_mut();
            st.focus_visible = visible;
            st.dirty = true;
            if st.focus == node {
                return;
            }
            st.caret = None;
            st.anchor = None;
            std::mem::replace(&mut st.focus, node)
        };
        if let Some(o) = old {
            self.fire_at(o, "blur", Event::default());
        }
        if let Some(n) = node {
            self.fire_at(n, "focus", Event::default());
        }
    }

    fn pointer_event(&self, el: NodeId, name: &str, under: Option<NodeId>) {
        let (value, key, cbs) = {
            let st = self.st.borrow();
            let dom = &st.dom;
            let row = under
                .and_then(|u| dom.closest(u, |n| dom.attr(n, "data-key").is_some()))
                .filter(|r| dom.is_ancestor(el, *r));
            let value = row
                .and_then(|r| dom.attr(r, "data-key"))
                .unwrap_or("")
                .to_owned();
            let cbs: Vec<u32> = dom
                .node(el)
                .listeners
                .iter()
                .filter(|(e, _)| e == name)
                .map(|(_, c)| *c)
                .collect();
            (value, "handle".to_owned(), cbs)
        };
        for cb in cbs {
            events::dispatch(
                cb,
                &Event {
                    value: value.clone(),
                    key: key.clone(),
                    ..Event::default()
                },
            );
        }
        self.st.borrow_mut().dirty = true;
    }

    /// Faqat shu elementning o'ziga (ko'tarilmaydigan voqealar: focus, blur).
    fn fire_at(&self, id: NodeId, name: &str, data: Event) {
        let cbs: Vec<u32> = {
            let st = self.st.borrow();
            st.dom
                .node(id)
                .listeners
                .iter()
                .filter(|(e, _)| e == name)
                .map(|(_, c)| *c)
                .collect()
        };
        for cb in cbs {
            events::dispatch(cb, &data);
        }
        self.st.borrow_mut().dirty = true;
    }

    /// Voqeani nishondan yuqoriga (bubbling) yuboradi. `claimed` — brauzer
    /// ko'prigidagidek: nishon bilan tinglovchi orasida boshqa boshqaruv elementi bor.
    pub fn fire(&self, target: NodeId, name: &str, data: Event) {
        let calls: Vec<(u32, bool, bool)> = {
            let st = self.st.borrow();
            let dom = &st.dom;
            let owner = dom.closest(target, |n| interactive(dom, n));
            let checked = dom.prop(target, "checked") == Some("true");
            let mut out = Vec::new();
            for el in ancestors(dom, target) {
                let claimed = owner.is_some_and(|o| o != el && dom.is_ancestor(el, o));
                out.extend(
                    dom.node(el)
                        .listeners
                        .iter()
                        .filter(|(e, _)| e == name)
                        .map(|(_, c)| (*c, claimed, checked)),
                );
            }
            out
        };
        for (cb, claimed, checked) in calls {
            let e = Event {
                claimed: data.claimed || claimed,
                checked: data.checked || checked,
                ..data.clone()
            };
            events::dispatch(cb, &e);
        }
        self.st.borrow_mut().dirty = true;
    }

    /// `title` atributli eng yaqin ota-element (o'zi ham).
    fn titled(&self, target: Option<NodeId>) -> Option<NodeId> {
        let st = self.st.borrow();
        let t = target?;
        ancestors(&st.dom, t).into_iter().find(|n| {
            st.dom
                .attr(*n, "title")
                .is_some_and(|v| !v.trim().is_empty())
        })
    }

    /// Ko'rsatkich ostidagi element o'zgarganda yorliq hisobini qayta boshlaydi.
    fn update_tip(&self, target: Option<NodeId>) {
        let titled = self.titled(target);
        let mut st = self.st.borrow_mut();
        if st.tip_suppressed.is_some() && st.tip_suppressed != titled {
            st.tip_suppressed = None;
        }
        if st.tooltip.map(|t| t.0) == titled {
            return;
        }
        if st.tooltip.is_some_and(|t| t.2) {
            st.dirty = true;
        }
        let now = st.now;
        st.tooltip = titled
            .filter(|n| st.tip_suppressed != Some(*n))
            .map(|n| (n, now, false));
    }

    /// Yorliqni yashiradi; `suppress` — shu element uchun qayta chiqmasin.
    fn hide_tip(&self, suppress: bool) {
        let mut st = self.st.borrow_mut();
        if let Some((node, _, shown)) = st.tooltip.take() {
            if shown {
                st.dirty = true;
            }
            if suppress {
                st.tip_suppressed = Some(node);
            }
        }
    }

    /// Hujjat sarlavhasi (`nur::set_title`).
    pub fn title(&self) -> String {
        self.st.borrow().title.clone()
    }

    /// Oynaga yuborilmagan yangi sarlavha.
    pub fn take_title(&self) -> Option<String> {
        let mut st = self.st.borrow_mut();
        std::mem::take(&mut st.title_pending).then(|| st.title.clone())
    }

    /// Oxirgi chizilgan kadrda kursor ko'rinadimi (miltillash; sinovlar uchun).
    pub fn caret_drawn(&self) -> bool {
        self.st.borrow().blink_drawn
    }

    /// Ko'rinib turgan maslahat yorlig'i matni (sinovlar uchun).
    pub fn tooltip_text(&self) -> Option<String> {
        let st = self.st.borrow();
        let (node, _, shown) = st.tooltip?;
        shown.then(|| st.dom.attr(node, "title").unwrap_or("").trim().to_string())
    }

    /// Vaqtni `now` ga suradi va muddati kelgan taymerlarni bajaradi.
    pub fn run_timers(&self, now: u64) {
        {
            let mut st = self.st.borrow_mut();
            st.now = st.now.max(now);
            if let Some((node, since, false)) = st.tooltip
                && st.now >= since + TIP_DELAY
            {
                st.tooltip = Some((node, since, true));
                st.dirty = true;
            }
            if st.autoscroll.is_some() {
                drop(st);
                self.autoscroll_tick();
                st = self.st.borrow_mut();
            }
            if st
                .focus
                .is_some_and(|f| st.text_stops.iter().any(|t| t.0 == f))
                && blink_on(st.now, st.blink_at) != st.blink_drawn
            {
                st.dirty = true;
            }
        }
        loop {
            let due = {
                let mut st = self.st.borrow_mut();
                st.now = st.now.max(now);
                st.timers.sort_by_key(|t| t.0);
                match st.timers.first() {
                    Some(&(at, ..)) if at <= st.now => Some(st.timers.remove(0)),
                    _ => None,
                }
            };
            match due {
                Some((_, cb, event)) => {
                    events::dispatch(cb, &event);
                    self.st.borrow_mut().dirty = true;
                }
                None => break,
            }
        }
        self.flush_focus();
    }

    fn flush_focus(&self) {
        let pending: Vec<_> = std::mem::take(&mut self.st.borrow_mut().focus_events);
        for (old, new) in pending {
            if let Some(o) = old {
                self.fire_at(o, "blur", Event::default());
            }
            if let Some(n) = new {
                self.fire_at(n, "focus", Event::default());
            }
        }
    }

    /// Keyingi taymergacha qolgan vaqt (ms).
    pub fn next_timer(&self) -> Option<u64> {
        let st = self.st.borrow();
        let tip = st
            .tooltip
            .filter(|t| !t.2)
            .map(|t| (t.1 + TIP_DELAY).saturating_sub(st.now));
        let blink = st
            .focus
            .filter(|f| st.text_stops.iter().any(|t| t.0 == *f))
            .and_then(|_| {
                let since = st.now.saturating_sub(st.blink_at);
                (since < BLINK_FOR).then(|| BLINK - since % BLINK)
            });
        st.timers
            .iter()
            .map(|t| t.0.saturating_sub(st.now))
            .chain(tip)
            .chain(blink)
            .min()
    }

    pub fn now(&self) -> u64 {
        self.st.borrow().now
    }

    /// Ekranga chizilgan matn (qatorlar `\n` bilan; kesilganlari `…` bilan).
    pub fn painted_text(&self) -> String {
        let st = self.st.borrow();
        let mut out = String::new();
        let mut last = None;
        for f in &st.frags {
            if last.is_some_and(|l| l != (f.para, f.line)) {
                out.push('\n');
            }
            out.push_str(&f.text);
            last = Some((f.para, f.line));
        }
        out
    }

    /// Chizilgan matn bo'laklari va ularning to'rtburchaklari (CSS px; sinovlar uchun).
    pub fn text_rects(&self) -> Vec<(String, Rect)> {
        self.st
            .borrow()
            .frags
            .iter()
            .map(|f| {
                (
                    f.text.clone(),
                    Rect {
                        x: f.x,
                        y: f.y,
                        w: f.w,
                        h: f.h,
                    },
                )
            })
            .collect()
    }

    /// Element matni bo'yicha qidirish (sinovlar uchun).
    pub fn find_text(&self, text: &str) -> Option<NodeId> {
        let st = self.st.borrow();
        let mut all = Vec::new();
        st.dom.walk(st.html, &mut all);
        all.into_iter()
            .filter(|n| st.dom.text(*n).is_some_and(|t| t.trim() == text))
            .find_map(|n| st.dom.node(n).parent)
    }

    /// Element chizilgan joy (CSS px), agar ko'rinsa. Paragraf ichidagi inline
    /// element (masalan, `span`) uchun — uni o'z ichiga olgan eng yaqin quti.
    /// Elementning joriy aylantirish siljishi (CSS px).
    pub fn scroll_of(&self, id: NodeId) -> f32 {
        self.st.borrow().scroll.get(&id).copied().unwrap_or(0.0)
    }

    pub fn rect_of(&self, id: NodeId) -> Option<Rect> {
        let st = self.st.borrow();
        ancestors(&st.dom, id)
            .into_iter()
            .find_map(|n| st.hits.iter().rev().find(|h| h.node == n).map(|h| h.rect))
    }

    /// `<select>` da hozir tanlangan variant matni.
    pub fn selected_option(&self, select: NodeId) -> Option<String> {
        let st = self.st.borrow();
        let options = options_of(&st.dom, select);
        options
            .iter()
            .find(|o| st.dom.prop(**o, "selected") == Some("true"))
            .or(options.first())
            .map(|o| st.dom.text_content(*o))
    }

    /// Teg bo'yicha birinchi ko'rinib turgan element (sinovlar uchun).
    pub fn find_by_tag(&self, tag: &str) -> Option<NodeId> {
        let st = self.st.borrow();
        let mut all = Vec::new();
        st.dom.walk(st.html, &mut all);
        all.into_iter()
            .find(|n| st.dom.tag(*n) == tag && st.hits.iter().any(|h| h.node == *n))
    }

    /// Atribut qiymati bo'yicha ko'rinadigan element (sinovlar uchun).
    pub fn find_by_attr(&self, name: &str, value: &str) -> Option<NodeId> {
        let st = self.st.borrow();
        let mut all = Vec::new();
        st.dom.walk(st.html, &mut all);
        all.into_iter()
            .find(|n| st.dom.attr(*n, name) == Some(value) && st.hits.iter().any(|h| h.node == *n))
    }

    /// `aria-label` bo'yicha element (sinovlar uchun).
    pub fn find_by_label(&self, label: &str) -> Option<NodeId> {
        let st = self.st.borrow();
        let mut all = Vec::new();
        st.dom.walk(st.html, &mut all);
        let rendered: std::collections::HashSet<NodeId> = st.hits.iter().map(|h| h.node).collect();
        all.into_iter()
            .filter(|n| st.dom.attr(*n, "aria-label") == Some(label))
            .find(|n| rendered.contains(n))
    }

    /// Brauzerdagi "Orqaga" tugmasi (tizim tugmasi) — sinovlar uchun.
    pub fn history_back_for_test(&self) {
        Backend::history_back(self, 1);
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.st.borrow().focus
    }

    pub fn class_of(&self, id: NodeId) -> String {
        self.st
            .borrow()
            .dom
            .attr(id, "class")
            .unwrap_or("")
            .to_owned()
    }

    pub fn value_of(&self, id: NodeId) -> String {
        self.st
            .borrow()
            .dom
            .prop(id, "value")
            .unwrap_or("")
            .to_owned()
    }

    fn load_storage(&self, key: &str) -> Option<String> {
        let path = self.st.borrow().storage_dir.clone()?.join(file_key(key));
        std::fs::read_to_string(path).ok()
    }
}

fn file_key(key: &str) -> String {
    key.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn interactive(dom: &Dom, n: NodeId) -> bool {
    match dom.tag(n) {
        "button" | "input" | "select" | "textarea" | "label" => true,
        "a" => dom.attr(n, "href").is_some(),
        _ => matches!(dom.attr(n, "role"), Some("button" | "switch")),
    }
}

fn ancestors(dom: &Dom, id: NodeId) -> Vec<NodeId> {
    let mut out = Vec::new();
    let mut cur = Some(id);
    while let Some(n) = cur {
        if dom.is_element(n) {
            out.push(n);
        }
        cur = dom.node(n).parent;
    }
    out
}

fn is_inert(dom: &Dom, id: NodeId) -> bool {
    ancestors(dom, id).into_iter().any(|n| dom.flag(n, "inert"))
}

/// Matn maydonining bir holati (bekor qilish uchun).
struct Snap {
    value: String,
    caret: usize,
    anchor: Option<usize>,
}

#[derive(Default)]
struct EditHistory {
    undo: Vec<Snap>,
    redo: Vec<Snap>,
    /// Oxirgi o'zgarishimizdan keyingi qiymat: boshqacha bo'lsa — dastur o'zgartirgan.
    current: Option<String>,
    /// Davom etayotgan yozish: kursor o'rni va vaqti.
    typing: Option<(usize, u64)>,
}

/// Aylantirish chizig'i (CSS px): ingichka, yumaloq tutqich element o'ng chetida.
#[derive(Clone, Copy, Debug)]
struct Scrollbar {
    node: NodeId,
    /// Gorizontal chiziq (pastki chetda): "o'ng/yuqori/balandlik" — o'qlar almashgan holda.
    horizontal: bool,
    /// Trek: x (o'ng chet), yuqori, balandlik.
    right: f32,
    top: f32,
    track_h: f32,
    thumb_y: f32,
    thumb_h: f32,
    content: f32,
    view: f32,
    clip: Option<raster::Clip>,
    look: BarStyle,
}

/// Aylantirish chizig'i ko'rinishi: (tutqich, trek) ranglari va ingichkalik.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct BarStyle {
    colors: Option<(Color, Color)>,
    thin: bool,
}

/// `interpolate-size: allow-keywords` elementlarining `height: auto` qiymati.
fn collect_auto_h(b: &layout::LBox, out: &mut HashMap<NodeId, f32>) {
    if b.style.interp_size
        && !b.style.transitions.is_empty()
        && let Some(n) = b.node
    {
        out.insert(n, b.auto_h);
    }
    for c in &b.children {
        collect_auto_h(c, out);
    }
}

fn collect_overscroll(b: &layout::LBox, out: &mut std::collections::HashSet<NodeId>) {
    if b.style.overscroll_contain
        && let Some(n) = b.node
    {
        out.insert(n);
    }
    for c in &b.children {
        collect_overscroll(c, out);
    }
}

fn collect_bar_styles(b: &layout::LBox, out: &mut HashMap<NodeId, BarStyle>) {
    let s = &b.style;
    if (s.bar_colors.is_some() || s.thin_scrollbar)
        && let Some(n) = b.node
    {
        out.insert(
            n,
            BarStyle {
                colors: s.bar_colors,
                thin: s.thin_scrollbar,
            },
        );
    }
    for c in &b.children {
        collect_bar_styles(c, out);
    }
}

impl Scrollbar {
    const HIT: f32 = 14.0;

    fn new(
        node: NodeId,
        rect: Rect,
        clip: Option<raster::Clip>,
        (content, view, off): (f32, f32, f32),
        horizontal: bool,
    ) -> Scrollbar {
        // Gorizontalda o'qlar almashadi: hisob bir xil.
        let rect = if horizontal {
            Rect {
                x: rect.y,
                y: rect.x,
                w: rect.h,
                h: rect.w,
            }
        } else {
            rect
        };
        // Ikkala chiziq bo'lsa, burchakda to'qnashmasin.
        let (top, track_h) = (
            rect.y + 3.0,
            (rect.h - if horizontal { 14.0 } else { 6.0 }).max(0.0),
        );
        let thumb_h = (track_h * view / content).clamp(24.0_f32.min(track_h), track_h);
        let max = (content - view).max(1e-3);
        Scrollbar {
            node,
            horizontal,
            right: rect.x + rect.w - 2.0,
            top,
            track_h,
            thumb_y: top + (off / max).clamp(0.0, 1.0) * (track_h - thumb_h),
            thumb_h,
            content,
            view,
            clip,
            look: BarStyle::default(),
        }
    }

    fn hit_track(&self, x: f32, y: f32) -> bool {
        let (x, y) = if self.horizontal { (y, x) } else { (x, y) };
        x >= self.right - Self::HIT
            && x <= self.right + 2.0
            && y >= self.top
            && y <= self.top + self.track_h
    }

    /// Chiziq bo'ylab koordinata (vertikalda y, gorizontalda x).
    fn along(&self, x: f32, y: f32) -> f32 {
        if self.horizontal { x } else { y }
    }

    fn hit_thumb(&self, y: f32) -> bool {
        y >= self.thumb_y && y <= self.thumb_y + self.thumb_h
    }

    /// Tutqich 1 px siljiganda kontent qancha siljiydi.
    fn ratio(&self) -> f32 {
        (self.content - self.view) / (self.track_h - self.thumb_h).max(1.0)
    }

    fn paint(&self, canvas: &mut Canvas, k: f32, active: bool) {
        let w = match (active, self.look.thin) {
            (true, false) => 8.0,
            (false, false) => 5.0,
            (true, true) => 5.0,
            (false, true) => 3.0,
        };
        let x = self.right - w;
        let clip = self.clip.unwrap_or(canvas.full()).intersect(canvas.full());
        let rect = |x: f32, y: f32, w: f32, h: f32| {
            let mut p = raster::Path::new();
            let (x, y, w, h) = if self.horizontal {
                (y, x, h, w)
            } else {
                (x, y, w, h)
            };
            p.rounded_rect(x * k, y * k, w * k, h * k, [w.min(h) * k / 2.0; 4], false);
            p
        };
        // `scrollbar-color`: berilgan ranglar (trek ham chiziladi).
        if let Some((thumb, track)) = self.look.colors {
            if track.a > 0.0 {
                canvas.fill_path(&rect(x, self.top, w, self.track_h), track, clip);
            }
            let thumb = if active {
                thumb
            } else {
                thumb.with_alpha(0.85)
            };
            canvas.fill_path(&rect(x, self.thumb_y, w, self.thumb_h), thumb, clip);
            return;
        }
        // Fon yorqinligiga qarab: och fonda to'q, to'q fonda och tutqich.
        let (mut cx, mut cy) = (
            ((x + w / 2.0) * k) as usize,
            ((self.thumb_y + self.thumb_h / 2.0) * k) as usize,
        );
        if self.horizontal {
            std::mem::swap(&mut cx, &mut cy);
        }
        let under = canvas
            .px
            .get(cy.min(canvas.h.saturating_sub(1)) * canvas.w + cx.min(canvas.w.saturating_sub(1)))
            .copied()
            .unwrap_or(0xFFFFFF);
        let lum = 0.299 * ((under >> 16) & 255) as f32
            + 0.587 * ((under >> 8) & 255) as f32
            + 0.114 * (under & 255) as f32;
        let ink = if lum < 110.0 {
            Color::WHITE
        } else {
            Color::BLACK
        };
        let alpha = if active { 0.5 } else { 0.3 };
        let mut p = raster::Path::new();
        let (mut rx, mut ry, mut rw, mut rh) = (x, self.thumb_y, w, self.thumb_h);
        if self.horizontal {
            (rx, ry, rw, rh) = (ry, rx, rh, rw);
        }
        p.rounded_rect(rx * k, ry * k, rw * k, rh * k, [w * k / 2.0; 4], false);
        canvas.fill_path(&p, ink.with_alpha(alpha), clip);
    }
}

/// `scrollbar-width: none` bo'lgan aylanuvchi elementlar.
fn collect_no_bars(b: &layout::LBox, out: &mut std::collections::HashSet<NodeId>) {
    if b.style.no_scrollbar
        && let Some(n) = b.node
    {
        out.insert(n);
    }
    for c in &b.children {
        collect_no_bars(c, out);
    }
}

/// Gorizontal aylanuvchilar: (kontent o'ng cheti, ko'rinish kengligi).
fn collect_extents_x(b: &layout::LBox, out: &mut HashMap<NodeId, (f32, f32)>) {
    if b.style.scroll_x
        && let Some(n) = b.node
    {
        let right = b
            .children
            .iter()
            .filter(|c| c.style.position != style::Position::Fixed)
            .map(|c| c.x + c.w + c.style.margin[1].or0(b.w))
            .fold(0.0, f32::max);
        let end = right + b.style.padding[1].or0(b.w) + b.style.border[1];
        out.insert(n, (end.max(b.w), b.w));
    }
    for c in &b.children {
        collect_extents_x(c, out);
    }
}

/// `container-type` li tugunlar: nomlari va kontent o'lchami.
fn collect_containers(b: &layout::LBox, out: &mut css::Containers) {
    if b.style.container_type != 0
        && let Some(n) = b.node
    {
        let (ih, iv) = b.insets(b.w);
        out.insert(
            n,
            (
                b.style.container_names.to_vec(),
                (b.w - ih).max(0.0),
                (b.h - iv).max(0.0),
            ),
        );
    }
    for c in &b.children {
        collect_containers(c, out);
    }
}

/// `scroll-margin-top` / `scroll-padding-top` berilgan tugunlar.
fn collect_scroll_insets(b: &layout::LBox, out: &mut HashMap<NodeId, (f32, f32)>) {
    let s = &b.style;
    if (s.scroll_margin_top != 0.0 || s.scroll_padding_top != 0.0)
        && let Some(n) = b.node
    {
        out.insert(n, (s.scroll_margin_top, s.scroll_padding_top));
    }
    for c in &b.children {
        collect_scroll_insets(c, out);
    }
}

/// `scroll-snap-type` li elementlar: bolalarning `scroll-snap-align` bo'yicha siljishlari.
fn collect_snaps(b: &layout::LBox, out: &mut HashMap<NodeId, (Vec<f32>, Vec<f32>, bool)>) {
    if b.style.snap & 3 != 0
        && let Some(n) = b.node
    {
        let s = &b.style;
        let (mut ys, mut xs) = (Vec::new(), Vec::new());
        for c in b.children.iter().filter(|c| c.style.snap_align != 0) {
            let (top, left) = (s.border[0], s.border[3]);
            let (vh, vw) = (
                b.h - s.border[0] - s.border[2],
                b.w - s.border[1] - s.border[3],
            );
            let at = |pos: f32, size: f32, start: f32, view: f32| match c.style.snap_align {
                2 => pos + size / 2.0 - start - view / 2.0,
                3 => pos + size - start - view,
                _ => pos - start,
            };
            // Vertikal "start" — `scroll-margin-top` va `scroll-padding-top` hisobga olinadi.
            let inset = if c.style.snap_align == 1 {
                c.style.scroll_margin_top + s.scroll_padding_top
            } else {
                0.0
            };
            if s.snap & 2 != 0 {
                ys.push((at(c.y, c.h, top, vh) - inset).max(0.0));
            }
            if s.snap & 1 != 0 {
                xs.push(at(c.x, c.w, left, vw).max(0.0));
            }
        }
        ys.sort_by(f32::total_cmp);
        xs.sort_by(f32::total_cmp);
        out.insert(n, (ys, xs, s.snap & 4 != 0));
    }
    for c in &b.children {
        collect_snaps(c, out);
    }
}

/// Snap: `mandatory` — harakat yo'nalishidagi keyingi nuqta; `proximity` — yaqin bo'lsa eng
/// yaqini (ko'rinish balandligining 30% ichida). `dir = 0` — eng yaqini.
fn snap_point(points: &[f32], from: f32, target: f32, dir: f32, mandatory: bool, view: f32) -> f32 {
    if points.is_empty() {
        return target;
    }
    let nearest = points
        .iter()
        .copied()
        .min_by(|a, b| (a - target).abs().total_cmp(&(b - target).abs()))
        .unwrap_or(target);
    if !mandatory {
        return if (nearest - target).abs() < view * 0.3 {
            nearest
        } else {
            target
        };
    }
    if dir > 0.0 {
        points
            .iter()
            .copied()
            .find(|p| *p > from + 0.5)
            .unwrap_or(target)
    } else if dir < 0.0 {
        points
            .iter()
            .rev()
            .copied()
            .find(|p| *p < from - 0.5)
            .unwrap_or(target)
    } else {
        nearest
    }
}

fn collect_extents(b: &layout::LBox, out: &mut HashMap<NodeId, (f32, f32)>) {
    if b.style.scroll
        && let Some(n) = b.node
    {
        out.insert(n, (b.content_bottom + b.style.padding[2].or0(0.0), b.h));
    }
    for c in &b.children {
        collect_extents(c, out);
    }
}

/// Hujjat balandligi: oqimdagi eng pastki quti (fixed elementlarsiz).
fn doc_height(b: &layout::LBox) -> f32 {
    fn walk(b: &layout::LBox, y: f32, max: &mut f32) {
        *max = max.max(y + b.h);
        if b.style.overflow_clip {
            return;
        }
        for c in &b.children {
            if c.style.position != style::Position::Fixed {
                walk(c, y + c.y, max);
            }
        }
    }
    let mut max = 0.0;
    walk(b, 0.0, &mut max);
    max
}

/// Sahifa foni: html yoki body foni (brauzerdagidek butun oynaga yoyiladi).
/// `<select>` ichidagi `<option>` lar.
fn options_of(dom: &Dom, select: NodeId) -> Vec<NodeId> {
    let mut all = Vec::new();
    dom.walk(select, &mut all);
    all.into_iter()
        .filter(|n| dom.tag(*n) == "option")
        .collect()
}

/// Elementning hisoblangan uslubi (ildizdan boshlab meros bilan).
fn style_chain(builder: &Builder, node: NodeId) -> style::Style {
    let mut chain = ancestors(builder.dom, node);
    chain.reverse();
    let mut s = style::Style::initial();
    s.font_size = 16.0;
    for n in chain {
        if builder.dom.is_element(n) {
            s = builder.style_of(n, &s);
        }
    }
    s
}

fn page_background(root: &layout::LBox) -> Color {
    if root.style.bg.is_visible() {
        return root.style.bg;
    }
    root.children
        .iter()
        .find(|c| c.style.bg.is_visible())
        .map_or(Color::WHITE, |c| c.style.bg)
}

/// UTC sana (`YYYY-MM-DD`) — kunlar sonidan fuqarolik sanasiga.
fn civil_today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs()) as i64;
    let offset: i64 = std::env::var("NUR_UTC_OFFSET")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let days = (secs + offset * 3600).div_euclid(86_400);
    // Howard Hinnant algoritmi.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

impl Backend for NativeBackend {
    fn create_element(&self, tag: &str) -> NodeId {
        self.st.borrow_mut().dom.push(Kind::Element {
            tag: tag.to_owned(),
            attrs: BTreeMap::new(),
            props: BTreeMap::new(),
            styles: BTreeMap::new(),
        })
    }

    fn create_text(&self, text: &str) -> NodeId {
        self.st.borrow_mut().dom.push(Kind::Text(text.to_owned()))
    }

    fn set_text(&self, node: NodeId, text: &str) {
        let mut st = self.st.borrow_mut();
        if let Kind::Text(t) = &mut st.dom.node_mut(node).kind {
            *t = text.to_owned();
        }
        st.dirty = true;
    }

    fn set_attribute(&self, node: NodeId, name: &str, value: &str) {
        let mut st = self.st.borrow_mut();
        if let Kind::Element { attrs, .. } = &mut st.dom.node_mut(node).kind {
            attrs.insert(name.into(), value.into());
        }
        st.dirty = true;
    }

    fn remove_attribute(&self, node: NodeId, name: &str) {
        let mut st = self.st.borrow_mut();
        if let Kind::Element { attrs, .. } = &mut st.dom.node_mut(node).kind {
            attrs.remove(name);
        }
        st.dirty = true;
    }

    fn set_property(&self, node: NodeId, name: &str, value: &str) {
        let mut st = self.st.borrow_mut();
        // Ilova qiymatni boshqasiga almashtirsa — kursor oxiriga (brauzerdagidek);
        // o'sha qiymatni qaytarsa (boshqariladigan maydon) — joyida qoladi.
        if name == "value" && st.focus == Some(node) && st.dom.prop(node, name) != Some(value) {
            st.caret = None;
            st.anchor = None;
        }
        if let Kind::Element { props, .. } = &mut st.dom.node_mut(node).kind {
            props.insert(name.into(), value.into());
        }
        st.dirty = true;
    }

    fn set_bool_property(&self, node: NodeId, name: &str, value: bool) {
        self.set_property(node, name, if value { "true" } else { "false" });
        // Brauzerdagidek: bu xossalar atributga ham aks etadi (`[hidden]` selektori uchun).
        if matches!(
            name,
            "hidden" | "disabled" | "inert" | "open" | "readOnly" | "required"
        ) {
            let attr = name.to_ascii_lowercase();
            if value {
                self.set_attribute(node, &attr, "");
            } else {
                self.remove_attribute(node, &attr);
            }
        }
    }

    fn set_style(&self, node: NodeId, name: &str, value: &str) {
        let mut st = self.st.borrow_mut();
        if let Kind::Element { styles, .. } = &mut st.dom.node_mut(node).kind {
            styles.insert(name.into(), value.into());
        }
        st.dirty = true;
    }

    fn append_child(&self, parent: NodeId, child: NodeId) {
        let mut st = self.st.borrow_mut();
        st.dom.detach(child);
        st.dom.node_mut(child).parent = Some(parent);
        st.dom.node_mut(parent).children.push(child);
        st.dirty = true;
    }

    fn insert_before(&self, parent: NodeId, child: NodeId, before: NodeId) {
        let mut st = self.st.borrow_mut();
        st.dom.detach(child);
        let pos = st
            .dom
            .node(parent)
            .children
            .iter()
            .position(|c| *c == before)
            .unwrap_or(st.dom.node(parent).children.len());
        st.dom.node_mut(child).parent = Some(parent);
        st.dom.node_mut(parent).children.insert(pos, child);
        st.dirty = true;
    }

    fn remove(&self, node: NodeId) {
        let mut st = self.st.borrow_mut();
        st.dom.detach(node);
        // Olib tashlangan qismdagi fokus va ko'rsatkich holati ham tozalanadi.
        if let Some(f) = st.focus
            && st.dom.is_ancestor(node, f)
        {
            st.focus = None;
        }
        st.hover.retain(|h| *h != node);
        st.dirty = true;
    }

    fn listen(&self, node: NodeId, event: &str, callback: u32) {
        self.st
            .borrow_mut()
            .dom
            .node_mut(node)
            .listeners
            .push((event.to_owned(), callback));
    }

    fn focus(&self, node: NodeId) {
        let mut st = self.st.borrow_mut();
        if st.focus != Some(node) {
            let old = st.focus.replace(node);
            st.focus_events.push((old, Some(node)));
            st.dirty = true;
        }
    }

    fn release(&self, node: NodeId) {
        let mut st = self.st.borrow_mut();
        let n = st.dom.node_mut(node);
        n.released = true;
        n.listeners.clear();
        n.children.clear();
        // Xotira: matn/atributlar ham bo'shatiladi (ID qayta ishlatilmaydi).
        n.kind = Kind::Text(String::new());
    }

    fn set_timeout(&self, ms: u32, callback: u32) {
        let mut st = self.st.borrow_mut();
        let at = st.now + u64::from(ms);
        st.timers.push((at, callback, Event::default()));
    }

    fn query(&self, selector: &str) -> Option<NodeId> {
        let id = selector.strip_prefix('#')?;
        let st = self.st.borrow();
        let mut all = Vec::new();
        st.dom.walk(st.html, &mut all);
        all.into_iter().find(|n| st.dom.attr(*n, "id") == Some(id))
    }

    fn add_stylesheet(&self, css: &str) {
        let mut st = self.st.borrow_mut();
        st.css.push(css.to_owned());
        st.sheet_media = None;
        st.dirty = true;
    }

    fn storage_get(&self, key: &str) -> Option<String> {
        if let Some(v) = self.st.borrow().storage.get(key) {
            return Some(v.clone());
        }
        let v = self.load_storage(key)?;
        self.st
            .borrow_mut()
            .storage
            .insert(key.to_owned(), v.clone());
        Some(v)
    }

    fn storage_set(&self, key: &str, value: &str) {
        let dir = {
            let mut st = self.st.borrow_mut();
            st.storage.insert(key.to_owned(), value.to_owned());
            st.storage_dir.clone()
        };
        if let Some(dir) = dir {
            let ok = std::fs::create_dir_all(&dir)
                .and_then(|()| std::fs::write(dir.join(file_key(key)), value));
            if let Err(e) = ok {
                eprintln!("nur-native: saqlab bo'lmadi: {e}");
            }
        }
    }

    fn log(&self, level: LogLevel, message: &str) {
        let tag = match level {
            LogLevel::Info => "info",
            LogLevel::Warn => "ogohlantirish",
            LogLevel::Error => "xato",
        };
        if !matches!(level, LogLevel::Info) {
            eprintln!("nur [{tag}]: {message}");
        }
        self.st.borrow_mut().logs.push((level, message.to_owned()));
    }

    fn today(&self) -> String {
        self.st.borrow().today.clone().unwrap_or_else(civil_today)
    }

    fn set_title(&self, title: &str) {
        let mut st = self.st.borrow_mut();
        if st.title != title {
            st.title = title.to_owned();
            st.title_pending = true;
        }
    }

    fn save_file(&self, name: &str, _mime: &str, content: &str) {
        let has_dir = self.st.borrow().storage_dir.is_some();
        if has_dir {
            let dir = std::env::var("HOME")
                .map(|h| PathBuf::from(h).join("Downloads"))
                .ok()
                .filter(|d| d.is_dir())
                .unwrap_or_else(|| PathBuf::from("."));
            let path = dir.join(name);
            match std::fs::write(&path, content) {
                Ok(()) => eprintln!("nur-native: fayl saqlandi: {}", path.display()),
                Err(e) => eprintln!("nur-native: faylni saqlab bo'lmadi: {e}"),
            }
        }
        self.st
            .borrow_mut()
            .saved
            .push((name.to_owned(), content.to_owned()));
    }

    fn history_push(&self, url: &str, state: u32, replace: bool) {
        let mut st = self.st.borrow_mut();
        let entry = (url.to_owned(), state);
        if replace {
            let i = st.history_index;
            st.history[i] = entry;
        } else {
            let at = st.history_index + 1;
            st.history.truncate(at);
            st.history.push(entry);
            st.history_index = at;
            let html = st.html;
            st.scroll.insert(html, 0.0);
        }
    }

    fn history_back(&self, steps: u32) {
        self.history_go(-(steps as i32));
    }

    fn location(&self) -> String {
        let st = self.st.borrow();
        st.history[st.history_index].0.clone()
    }

    fn history_listen(&self, callback: u32) {
        self.st.borrow_mut().history_callback = callback;
    }
}

impl NativeBackend {
    /// Tarixda `delta` qadam (manfiy — orqaga, musbat — oldinga), brauzerdagidek.
    pub fn history_go(&self, delta: i32) {
        let mut st = self.st.borrow_mut();
        let last = st.history.len().saturating_sub(1) as i64;
        let target = (st.history_index as i64 + i64::from(delta)).clamp(0, last) as usize;
        if target == st.history_index {
            return;
        }
        st.history_index = target;
        let (url, state) = st.history[target].clone();
        let cb = st.history_callback;
        if cb != 0 {
            let now = st.now;
            st.timers.push((
                now,
                cb,
                Event {
                    value: if state == 0 {
                        String::new()
                    } else {
                        state.to_string()
                    },
                    key: url,
                    ..Event::default()
                },
            ));
        }
    }
}

/// Ilovani o'rnatadi (oynasiz). Ko'p ishlatiladigan qism: [`run`] va [`Headless`].
fn mount<V: Widget>(backend: &Rc<NativeBackend>, app: impl FnOnce() -> V) {
    backend::install(backend.clone());
    nur::mount_with_theme("#app", &Theme::default(), app);
    backend.run_timers(0);
}

/// Oynasiz ishlatish: testlar, skrinshotlar, server tomonda rasm chizish.
/// Nuqta ustidagi belgilanadigan ko'rinadigan matn bo'lagi.
fn over_frag(frags: &[render::TextFrag], x: f32, y: f32) -> Option<usize> {
    frags.iter().position(|f| {
        f.visible && f.selectable && x >= f.x && x < f.x + f.w && y >= f.y && y < f.y + f.h
    })
}

/// Kontekst menyusi bandlari — Ctrl bilan bosiladigan tugmalar.
const MENU_KEYS: [&str; 4] = ["x", "c", "v", "a"];

/// Kursor miltillashi: yarim davr va qancha vaqt miltillashi (keyin yonib turadi).
const BLINK: u64 = 530;
const BLINK_FOR: u64 = 10_000;

/// Kursor `now` paytida ko'rinadimi (`at` — oxirgi siljish).
fn blink_on(now: u64, at: u64) -> bool {
    let since = now.saturating_sub(at);
    since >= BLINK_FOR || (since / BLINK) % 2 == 0
}

/// Maslahat yorlig'i chiqquncha kutish (ms).
const TIP_DELAY: u64 = 600;

pub struct Headless {
    pub backend: Rc<NativeBackend>,
    pub fonts: Fonts,
}

impl Headless {
    pub fn new<V: Widget>(opts: &Options, app: impl FnOnce() -> V) -> Option<Self> {
        let fonts = Fonts::system()?;
        let backend = NativeBackend::new(opts);
        mount(&backend, app);
        Some(Self { backend, fonts })
    }

    pub fn render(&self) -> Canvas {
        self.backend.render(&self.fonts)
    }

    pub fn save_png(&self, path: &str) -> std::io::Result<()> {
        let c = self.render();
        std::fs::write(path, png::encode(c.w, c.h, &c.rgb()))
    }

    /// Element markaziga bosish (avval kadr chiziladi — joylar yangilanadi).
    pub fn click(&self, id: NodeId) -> bool {
        self.render();
        let Some(r) = self.backend.rect_of(id) else {
            return false;
        };
        let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        self.click_at(x, y);
        true
    }

    pub fn click_at(&self, x: f32, y: f32) {
        self.backend.pointer_move(x, y);
        self.backend.pointer_down(x, y);
        self.backend.pointer_up(x, y);
        self.advance(0);
    }

    pub fn click_text(&self, text: &str) -> bool {
        self.backend.find_text(text).is_some_and(|n| self.click(n))
    }

    /// Animatsiyalar tugaguncha kadrlarni 16 ms qadam bilan chizadi (ko'pi bilan 2 s).
    pub fn settle(&self) {
        self.render();
        let mut left = 2000;
        while self.backend.is_animating() && left > 0 {
            self.advance(16);
            self.render();
            left -= 16;
        }
    }

    pub fn advance(&self, ms: u64) {
        let now = self.backend.now() + ms;
        self.backend.run_timers(now);
    }
}

/// Ilovani native oynada ishga tushiradi (Linux, X11). Oyna yopilguncha qaytmaydi.
pub fn run<V: Widget>(opts: Options, app: impl FnOnce() -> V) -> std::io::Result<()> {
    let fonts = Fonts::system().ok_or_else(|| {
        std::io::Error::other(
            "TrueType shrift topilmadi (NUR_FONT=/yo'l/shrift.ttf bilan ko'rsating)",
        )
    })?;
    let mut opts = opts;
    if !opts.dark_set {
        opts.dark = system_prefers_dark();
    }
    let backend = NativeBackend::new(&opts);
    let reduced = std::env::var_os("NUR_REDUCED_MOTION").is_some_and(|v| v != "0");
    backend.set_reduced_motion(reduced);
    backend.set_smooth_scroll(!reduced && std::env::var_os("NUR_NO_SMOOTH").is_none());
    mount(&backend, app);
    let k = backend.scale();
    // Oldingi safar yopilgandagi o'lcham (bo'lmasa — `Options` dagisi).
    let (ow, oh) = Backend::storage_get(&*backend, window::WINDOW_KEY)
        .and_then(|s| {
            // "en bo'y" yoki "en bo'y max" (kattalashtirilgan holda yopilgan).
            let mut it = s.split_whitespace();
            Some((
                it.next()?.parse::<f32>().ok()?,
                it.next()?.parse::<f32>().ok()?,
            ))
        })
        .filter(|(w, h)| (240.0..8192.0).contains(w) && (240.0..8192.0).contains(h))
        .unwrap_or((opts.width as f32, opts.height as f32));
    let (w, h) = ((ow * k).round() as u16, (oh * k).round() as u16);
    // Wayland (WAYLAND_DISPLAY bo'lsa), aks holda X11. NUR_BACKEND=x11|wayland bilan
    // majburlash mumkin.
    let choice = std::env::var("NUR_BACKEND").unwrap_or_default();
    #[cfg(all(target_os = "linux", target_pointer_width = "64"))]
    if choice != "x11" && (choice == "wayland" || std::env::var_os("WAYLAND_DISPLAY").is_some()) {
        match wayland::Wl::connect(&opts.title, u32::from(w), u32::from(h)) {
            Ok(mut win) => return window::event_loop(&mut win, &backend, &fonts),
            Err(e) if choice == "wayland" || std::env::var_os("DISPLAY").is_none() => {
                return Err(e);
            }
            Err(e) => eprintln!("nur-native: Wayland ishlamadi ({e}), X11 ga o'tamiz"),
        }
    }
    let _ = choice;
    // Eng kichik oyna: 240 CSS px (Wayland'dagi set_min_size bilan bir xil).
    let min = (240.0 * k).round() as u16;
    let mut conn = x11::Conn::connect(&opts.title, w, h, min)?;
    if let Some(svg) = &opts.icon {
        let sizes: Vec<(usize, Vec<u32>)> = [16, 32, 48, 64, 128]
            .into_iter()
            .filter_map(|n| icon::rasterize(svg, n).map(|px| (n, px)))
            .collect();
        conn.set_icon(&sizes)?;
    }
    // HiDPI: masshtab berilmagan bo'lsa — ish stolining `Xft.dpi` (yoki `GDK_SCALE`).
    if std::env::var_os("NUR_SCALE").is_none() && (opts.scale - 1.0).abs() < 1e-3 {
        let gdk = std::env::var("GDK_SCALE")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok());
        let density = match gdk {
            Some(g) => Some(g),
            None => conn.xft_dpi()?.map(|d| d / 96.0),
        }
        .filter(|d| (1.05..=4.0).contains(d));
        if let Some(d) = density {
            // Oyna shu zichlikka mos kattalashtiriladi; voqealar sikli `Scale` oladi.
            conn.resize(
                (f32::from(w) * d).round() as u16,
                (f32::from(h) * d).round() as u16,
            )?;
            conn.set_min_size((f32::from(min) * d).round() as u16)?;
            conn.density = Some(d);
        }
    }
    window::event_loop(&mut conn, &backend, &fonts)
}

/// Sonning kasr qismidagi raqamlar soni (qadamni formatlash uchun).
fn step_decimals(v: f64) -> usize {
    let s = format!("{v}");
    s.split_once('.').map_or(0, |(_, f)| f.len().min(10))
}

/// `(x, y)` textarea'ning o'lcham tutqichi (o'ng past burchak, 14 px) ustidami
/// (va uni boshqa element yopmaganmi).
fn grip_at(st: &St, x: f32, y: f32) -> Option<(NodeId, layout::Rect, f32)> {
    const SIZE: f32 = 14.0;
    if st.grips.is_empty() {
        return None;
    }
    let (px, py) = ((x * st.k) as i32, (y * st.k) as i32);
    let top = st.hits.iter().rev().find(|h| {
        let r = h.rect;
        let inside = x >= r.x && y >= r.y && x < r.x + r.w && y < r.y + r.h;
        inside && px >= h.clip.x0 && py >= h.clip.y0 && px < h.clip.x1 && py < h.clip.y1
    })?;
    let &(node, extra) = st.grips.iter().find(|g| g.0 == top.node)?;
    let r = top.rect;
    (x >= r.x + r.w - SIZE && y >= r.y + r.h - SIZE).then_some((node, r, extra))
}
