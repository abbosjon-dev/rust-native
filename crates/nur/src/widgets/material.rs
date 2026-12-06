//! Sahifa tuzilmasi va Material uslubidagi widgetlar.

use super::icon::{Icon, IconData};
use super::messenger::Messenger;
use super::style::EdgeInsets;
use super::{Child, Children, lazy};
use crate::reactive::Signal;
use crate::theme::ThemeMode;
use crate::view::{IntoProp, View, Widget, el, text};

/// Sahifa skeleti: yuqori panel, asosiy qism, suzuvchi tugma va xabarlar (SnackBar).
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

    /// Yorug'/qorong'i rejimni boshqaradi (standart: tizim sozlamasi).
    pub fn theme_mode(mut self, mode: Signal<ThemeMode>) -> Self {
        self.theme_mode = Some(mode);
        self
    }
}

impl Widget for Scaffold {
    fn into_view(self) -> View {
        let mut root = el("div").class("nur-scaffold");
        if let Some(mode) = self.theme_mode {
            root = root.attr("data-theme", move || mode.get().as_str());
        }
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
        if let Some(messenger) = Messenger::try_of() {
            root = root.child(messenger.host());
        }
        root.into_view()
    }
}

/// Sahifa yuqorisidagi panel: chapda `leading`, sarlavha, o'ngda `actions`.
#[derive(Default)]
pub struct AppBar {
    leading: Option<Child>,
    title: Option<Child>,
    actions: Vec<Child>,
}

impl AppBar {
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

    pub fn actions(mut self, actions: impl Children) -> Self {
        actions.collect_into(&mut self.actions);
        self
    }
}

impl Widget for AppBar {
    fn into_view(self) -> View {
        let mut root = el("header").class("nur-appbar");
        if let Some(leading) = self.leading {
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

    pub fn on_double_tap(mut self, f: impl FnMut() + 'static) -> Self {
        self.on_double_tap = Some(Box::new(f));
        self
    }
}

impl Widget for ListTile {
    fn into_view(self) -> View {
        let mut root = el("div").class("nur-tile");
        if let Some(f) = self.on_tap {
            root = root
                .class("nur-tile--tap")
                .attr("tabindex", "0")
                .attr("role", "button")
                .on_click(f);
        }
        if let Some(f) = self.on_double_tap {
            root = root.on_dblclick(f);
        }
        if let Some(leading) = self.leading {
            root = root.child(leading());
        }
        let mut body = el("div").class("nur-tile__text");
        if let Some(title) = self.title {
            body = body.child(title());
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
}

impl Chip {
    pub fn new(label: impl IntoProp) -> Self {
        Self {
            label: label.into_prop(),
            icon: None,
            tone: "",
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
}

impl Widget for Chip {
    fn into_view(self) -> View {
        let mut root = el("span").class("nur-chip").class(self.tone);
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
                (v1().clamp(0.0, 1.0) * 100.0).round() as u32
            })
            .child(
                el("div")
                    .class("nur-progress__bar")
                    .style("width", move || {
                        format!("{:.2}%", v2().clamp(0.0, 1.0) * 100.0)
                    }),
            )
            .into_view()
    }
}
