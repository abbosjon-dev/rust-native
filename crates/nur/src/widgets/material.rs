//! Sahifa tuzilmasi va Material uslubidagi widgetlar.

use super::button::IconButton;
use super::dialog::{Drawer, show_dialog};
use super::icon::Icons;
use super::icon::{Icon, IconData};
use super::navigator::{BackButton, RouteInfo};
use crate::reactive::{provide_context, use_context};
use std::rc::Rc;

/// `Scaffold` menyusi: `AppBar` uni topib, "Menyu" tugmasini qo'yadi.
#[derive(Clone)]
struct ScaffoldDrawer(Rc<dyn Fn() -> Drawer>);
use super::style::EdgeInsets;
use super::{Child, Children, lazy};
use crate::reactive::Signal;
use crate::theme::ThemeMode;
use crate::view::{IntoProp, View, Widget, el, text};

/// Sahifa skeleti: yuqori panel, asosiy qism va suzuvchi tugma.
///
/// ```ignore
/// Scaffold::new()
///     .app_bar(AppBar::new().title(Text::new("Vazifa")))
///     .body(Center::new(Text::new("Salom")))
/// ```
#[derive(Default)]
pub struct Scaffold {
    app_bar: Option<Child>,
    body: Option<Child>,
    fab: Option<Child>,
    theme_mode: Option<Signal<ThemeMode>>,
    drawer: Option<ScaffoldDrawer>,
}

impl Scaffold {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn app_bar(mut self, app_bar: AppBar) -> Self {
        self.app_bar = Some(lazy(app_bar));
        self
    }

    pub fn body(mut self, body: impl Widget + 'static) -> Self {
        self.body = Some(lazy(body));
        self
    }

    pub fn floating_action_button(mut self, fab: impl Widget + 'static) -> Self {
        self.fab = Some(lazy(fab));
        self
    }

    /// Chap menyu. Har ochilganda qaytadan quriladi, shuning uchun funksiya beriladi:
    /// `.drawer(|| Drawer::new().children((...)))`.
    pub fn drawer(mut self, drawer: impl Fn() -> Drawer + 'static) -> Self {
        self.drawer = Some(ScaffoldDrawer(Rc::new(drawer)));
        self
    }

    /// Yorug'/qorong'i rejimni boshqaradi (standart: tizim sozlamasi).
    /// Ko'p sahifali ilovada buni [`super::App::theme_mode`] da bering.
    pub fn theme_mode(mut self, mode: Signal<ThemeMode>) -> Self {
        self.theme_mode = Some(mode);
        self
    }
}

impl Widget for Scaffold {
    fn into_view(self) -> View {
        if let Some(mode) = self.theme_mode {
            super::app::follow_theme(mode);
        }
        if let Some(drawer) = self.drawer {
            provide_context(drawer);
        }
        let mut root = el("div").class("nur-scaffold");
        if let Some(app_bar) = self.app_bar {
            root = root.child(app_bar());
        }
        let mut main = el("main").class("nur-scaffold__body");
        if let Some(body) = self.body {
            main = main.child(body());
        }
        root = root.child(main);
        if let Some(fab) = self.fab {
            root = root.child(fab());
        }
        root.into_view()
    }
}

/// Sahifa yuqorisidagi panel: chapda `leading`, sarlavha, o'ngda `actions`.
///
/// Ichki sahifada (`Navigator`da bosh sahifa emas) `leading` berilmasa,
/// Flutter'dagidek avtomatik "Orqaga" tugmasi qo'yiladi.
pub struct AppBar {
    leading: Option<Child>,
    title: Option<Child>,
    actions: Vec<Child>,
    imply_leading: bool,
}

impl Default for AppBar {
    fn default() -> Self {
        Self {
            leading: None,
            title: None,
            actions: Vec::new(),
            imply_leading: true,
        }
    }
}

impl AppBar {
    pub fn new() -> Self {
        Self::default()
    }

    /// `false` — avtomatik "Orqaga" tugmasini qo'ymaslik.
    pub fn automatically_imply_leading(mut self, value: bool) -> Self {
        self.imply_leading = value;
        self
    }

    pub fn leading(mut self, widget: impl Widget + 'static) -> Self {
        self.leading = Some(lazy(widget));
        self
    }

    pub fn title(mut self, widget: impl Widget + 'static) -> Self {
        self.title = Some(lazy(widget));
        self
    }

    pub fn actions(mut self, actions: impl Children) -> Self {
        actions.collect_into(&mut self.actions);
        self
    }
}

impl Widget for AppBar {
    fn into_view(self) -> View {
        let mut root = el("header").class("nur-appbar");
        let leading = self.leading.or_else(|| {
            if !self.imply_leading {
                return None;
            }
            if RouteInfo::of().is_some_and(|r| r.depth > 0) {
                return Some(lazy(BackButton));
            }
            let ScaffoldDrawer(drawer) = use_context::<ScaffoldDrawer>()?;
            Some(lazy(
                IconButton::new(Icons::MENU)
                    .tooltip("Menyu")
                    .on_pressed(move || {
                        let drawer = drawer.clone();
                        show_dialog(move |_| drawer());
                    }),
            ))
        });
        if let Some(leading) = leading {
            root = root.child(el("div").class("nur-appbar__leading").child(leading()));
        }
        let mut title = el("div").class("nur-appbar__title");
        if let Some(t) = self.title {
            title = title.child(t());
        }
        root = root.child(title);
        let mut actions = el("div").class("nur-appbar__actions");
        for action in self.actions {
            actions = actions.child(action());
        }
        root.child(actions).into_view()
    }
}

/// Yumaloq burchakli, soyali panel.
#[derive(Default)]
pub struct Card {
    padding: Option<EdgeInsets>,
    child: Option<Child>,
}

impl Card {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn padding(mut self, insets: EdgeInsets) -> Self {
        self.padding = Some(insets);
        self
    }

    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(lazy(child));
        self
    }
}

impl Widget for Card {
    fn into_view(self) -> View {
        let mut root = el("section").class("nur-card");
        if let Some(p) = self.padding {
            root = root.style("padding", p.css());
        }
        if let Some(child) = self.child {
            root = root.child(child());
        }
        root.into_view()
    }
}

/// Ro'yxat qatori: `leading` | sarlavha + izoh | `trailing`.
#[derive(Default)]
pub struct ListTile {
    leading: Option<Child>,
    title: Option<Child>,
    subtitle: Option<Child>,
    trailing: Vec<Child>,
    on_tap: Option<Box<dyn FnMut()>>,
    on_double_tap: Option<Box<dyn FnMut()>>,
    selected: Option<crate::view::BoolProp>,
}

impl ListTile {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn leading(mut self, widget: impl Widget + 'static) -> Self {
        self.leading = Some(lazy(widget));
        self
    }

    pub fn title(mut self, widget: impl Widget + 'static) -> Self {
        self.title = Some(lazy(widget));
        self
    }

    pub fn subtitle(mut self, widget: impl Widget + 'static) -> Self {
        self.subtitle = Some(lazy(widget));
        self
    }

    /// O'ng tomondagi widgetlar (bitta yoki tuple).
    pub fn trailing(mut self, widgets: impl Children) -> Self {
        widgets.collect_into(&mut self.trailing);
        self
    }

    pub fn on_tap(mut self, f: impl FnMut() + 'static) -> Self {
        self.on_tap = Some(Box::new(f));
        self
    }

    /// Tanlangan holat (masalan, menyudagi joriy sahifa). Reaktiv bo'lishi mumkin.
    pub fn selected(mut self, selected: impl crate::view::IntoBool) -> Self {
        self.selected = Some(selected.into_bool());
        self
    }

    pub fn on_double_tap(mut self, f: impl FnMut() + 'static) -> Self {
        self.on_double_tap = Some(Box::new(f));
        self
    }
}

impl Widget for ListTile {
    fn into_view(self) -> View {
        let mut root = el("div").class("nur-tile");
        match self.selected {
            Some(crate::view::BoolProp::Static(true)) => {
                root = root
                    .class("nur-tile--selected")
                    .attr("aria-current", "page");
            }
            Some(crate::view::BoolProp::Dynamic(f)) => {
                let f = Rc::new(f);
                let g = f.clone();
                root = root
                    .class_if("nur-tile--selected", move || f())
                    .attr("aria-current", move || if g() { "page" } else { "false" });
            }
            _ => {}
        }
        if let Some(f) = self.on_tap {
            // Ichkaridagi tugma/checkbox bosilsa — qator emas, o'sha element ishlaydi.
            let f = std::rc::Rc::new(std::cell::RefCell::new(f));
            let on_key = f.clone();
            root = root
                .class("nur-tile--tap")
                .attr("tabindex", "0")
                .attr("role", "button")
                .on_click(move || (f.borrow_mut())())
                .on("keydown", move |e| {
                    if !e.claimed && matches!(e.key.as_str(), "Enter" | " ") {
                        (on_key.borrow_mut())()
                    }
                });
        }
        if let Some(f) = self.on_double_tap {
            root = root.on_dblclick(f);
        }
        if let Some(leading) = self.leading {
            root = root.child(leading());
        }
        let mut body = el("div").class("nur-tile__text");
        if let Some(title) = self.title {
            body = body.child(el("div").class("nur-tile__title").child(title()));
        }
        if let Some(subtitle) = self.subtitle {
            body = body.child(el("div").class("nur-tile__subtitle").child(subtitle()));
        }
        root = root.child(body);
        if !self.trailing.is_empty() {
            let mut trailing = el("div").class("nur-tile__trailing");
            for t in self.trailing {
                trailing = trailing.child(t());
            }
            root = root.child(trailing);
        }
        root.into_view()
    }
}

/// Ajratuvchi chiziq.
#[derive(Default)]
pub struct Divider {
    indent: u32,
}

impl Divider {
    pub fn new() -> Self {
        Self::default()
    }

    /// Chap tomondan chekinish (px).
    pub fn indent(mut self, px: u32) -> Self {
        self.indent = px;
        self
    }
}

impl Widget for Divider {
    fn into_view(self) -> View {
        let mut root = el("hr").class("nur-divider");
        if self.indent > 0 {
            root = root.style("margin-left", format!("{}px", self.indent));
        }
        root.into_view()
    }
}

/// Kichik yorliq: holat yoki hisob ko'rsatish uchun.
pub struct Chip {
    label: crate::view::Prop,
    icon: Option<IconData>,
    tone: &'static str,
    dense: bool,
}

impl Chip {
    pub fn new(label: impl IntoProp) -> Self {
        Self {
            label: label.into_prop(),
            icon: None,
            tone: "",
            dense: false,
        }
    }

    pub fn icon(mut self, icon: IconData) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Asosiy rangda.
    pub fn primary(mut self) -> Self {
        self.tone = "nur-chip--primary";
        self
    }

    /// Muvaffaqiyat (yashil) rangda.
    pub fn success(mut self) -> Self {
        self.tone = "nur-chip--success";
        self
    }

    /// Xavf/ogohlantirish (qizil) rangda.
    pub fn danger(mut self) -> Self {
        self.tone = "nur-chip--danger";
        self
    }

    /// Ixcham o'lcham (ro'yxat qatori ichida).
    pub fn dense(mut self) -> Self {
        self.dense = true;
        self
    }
}

impl Widget for Chip {
    fn into_view(self) -> View {
        let mut root = el("span").class("nur-chip").class(self.tone);
        if self.dense {
            root = root.class("nur-chip--dense");
        }
        if let Some(icon) = self.icon {
            root = root.child(Icon::new(icon));
        }
        root.child(text(self.label)).into_view()
    }
}

/// Chiziqli jarayon ko'rsatkichi. Qiymat 0.0 – 1.0 (reaktiv).
pub struct LinearProgress {
    value: Box<dyn Fn() -> f32>,
}

impl LinearProgress {
    pub fn new(value: impl Fn() -> f32 + 'static) -> Self {
        Self {
            value: Box::new(value),
        }
    }
}

impl Widget for LinearProgress {
    fn into_view(self) -> View {
        let value = std::rc::Rc::new(self.value);
        let (v1, v2) = (value.clone(), value);
        el("div")
            .class("nur-progress")
            .attr("role", "progressbar")
            .attr("aria-valuemin", "0")
            .attr("aria-valuemax", "100")
            .attr("aria-valuenow", move || {
                let v = v1();
                let v = if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) };
                (v * 100.0 + 0.5) as u32
            })
            .child(
                el("div")
                    .class("nur-progress__bar")
                    .style("width", move || super::style::percent(v2())),
            )
            .into_view()
    }
}
