//! Joylashuv widgetlari.

use super::style::{Color, CrossAxisAlignment, EdgeInsets, MainAxisAlignment};
use super::{Child, Children, lazy};
use crate::view::{El, View, Widget, el};

fn append(mut parent: El, children: Vec<Child>) -> El {
    for child in children {
        parent = parent.child(child());
    }
    parent
}

// ───────────────────────────── Column / Row ─────────────────────────────

struct Flex {
    spacing: u32,
    main: MainAxisAlignment,
    cross: CrossAxisAlignment,
    children: Vec<Child>,
}

impl Flex {
    fn build(self, direction: &str, wrap: bool) -> View {
        let mut root = el("div")
            .class("nur-flex")
            .style("flex-direction", direction)
            .style("align-items", self.cross.css());
        if self.spacing > 0 {
            root = root.style("gap", format!("{}px", self.spacing));
        }
        if self.main != MainAxisAlignment::Start {
            root = root.style("justify-content", self.main.css());
        }
        if wrap {
            root = root.style("flex-wrap", "wrap");
        }
        append(root, self.children).into_view()
    }
}

macro_rules! flex_widget {
    ($(#[$doc:meta])* $name:ident, $direction:literal, $cross:expr, $wrap:expr) => {
        $(#[$doc])*
        pub struct $name {
            flex: Flex,
            wrap: bool,
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl $name {
            pub fn new() -> Self {
                Self {
                    flex: Flex {
                        spacing: 0,
                        main: MainAxisAlignment::Start,
                        cross: $cross,
                        children: Vec::new(),
                    },
                    wrap: $wrap,
                }
            }

            /// Bolalar orasidagi masofa (px).
            pub fn spacing(mut self, px: u32) -> Self {
                self.flex.spacing = px;
                self
            }

            pub fn main_axis(mut self, align: MainAxisAlignment) -> Self {
                self.flex.main = align;
                self
            }

            pub fn cross_axis(mut self, align: CrossAxisAlignment) -> Self {
                self.flex.cross = align;
                self
            }

            pub fn child(mut self, child: impl Widget + 'static) -> Self {
                self.flex.children.push(lazy(child));
                self
            }

            pub fn children(mut self, children: impl Children) -> Self {
                children.collect_into(&mut self.flex.children);
                self
            }
        }

        impl Widget for $name {
            fn into_view(self) -> View {
                self.flex.build($direction, self.wrap)
            }
        }
    };
}

flex_widget!(
    /// Bolalarni ustma-ust joylaydi. Standart: ko'ndalang o'qda cho'ziladi (`Stretch`).
    Column,
    "column",
    CrossAxisAlignment::Stretch,
    false
);

flex_widget!(
    /// Bolalarni yonma-yon joylaydi. Standart: vertikal markazda (`Center`).
    Row,
    "row",
    CrossAxisAlignment::Center,
    false
);

flex_widget!(
    /// Joy yetmasa keyingi qatorga o'tadigan `Row`.
    Wrap,
    "row",
    CrossAxisAlignment::Center,
    true
);

impl Row {
    /// Joy yetmasa keyingi qatorga o'tkazadi.
    pub fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }
}

// ───────────────────────────── Bitta bolali ─────────────────────────────

/// Bolani markazga joylaydi.
pub struct Center(Child);

impl Center {
    pub fn new(child: impl Widget + 'static) -> Self {
        Self(lazy(child))
    }
}

impl Widget for Center {
    fn into_view(self) -> View {
        el("div").class("nur-center").child(self.0()).into_view()
    }
}

/// Bola atrofida bo'sh joy.
pub struct Padding {
    insets: EdgeInsets,
    child: Child,
}

impl Padding {
    pub fn new(insets: EdgeInsets, child: impl Widget + 'static) -> Self {
        Self {
            insets,
            child: lazy(child),
        }
    }

    pub fn all(px: u32, child: impl Widget + 'static) -> Self {
        Self::new(EdgeInsets::all(px), child)
    }
}

impl Widget for Padding {
    fn into_view(self) -> View {
        el("div")
            .class("nur-box")
            .style("padding", self.insets.css())
            .child((self.child)())
            .into_view()
    }
}

/// Aniq o'lchamli quti yoki bo'sh oraliq.
pub struct SizedBox {
    width: Option<u32>,
    height: Option<u32>,
    child: Option<Child>,
}

impl SizedBox {
    pub fn width(px: u32) -> Self {
        Self {
            width: Some(px),
            height: None,
            child: None,
        }
    }

    pub fn height(px: u32) -> Self {
        Self {
            width: None,
            height: Some(px),
            child: None,
        }
    }

    pub fn square(px: u32) -> Self {
        Self {
            width: Some(px),
            height: Some(px),
            child: None,
        }
    }

    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(lazy(child));
        self
    }
}

impl Widget for SizedBox {
    fn into_view(self) -> View {
        let mut root = el("div").class("nur-box").style("flex-shrink", "0");
        if let Some(w) = self.width {
            root = root.style("width", format!("{w}px"));
        }
        if let Some(h) = self.height {
            root = root.style("height", format!("{h}px"));
        }
        if let Some(child) = self.child {
            root = root.child(child());
        }
        root.into_view()
    }
}

/// `Row`/`Column` ichida bo'sh joyni egallaydi.
pub struct Expanded {
    flex: u32,
    child: Child,
}

impl Expanded {
    pub fn new(child: impl Widget + 'static) -> Self {
        Self {
            flex: 1,
            child: lazy(child),
        }
    }

    /// Bir nechta `Expanded` orasida joy ulushi.
    pub fn flex(mut self, flex: u32) -> Self {
        self.flex = flex.max(1);
        self
    }
}

impl Widget for Expanded {
    fn into_view(self) -> View {
        el("div")
            .class("nur-expanded")
            .style("flex-grow", self.flex.to_string())
            .child((self.child)())
            .into_view()
    }
}

/// Bo'sh joyni egallab, qo'shnilarni chetga suradi.
#[derive(Default)]
pub struct Spacer;

impl Spacer {
    pub fn new() -> Self {
        Self
    }
}

impl Widget for Spacer {
    fn into_view(self) -> View {
        el("div").class("nur-spacer").into_view()
    }
}

/// Eng kengligi cheklangan va gorizontal markazlangan quti (sahifa kontenti uchun).
pub struct ConstrainedBox {
    max_width: u32,
    child: Child,
}

impl ConstrainedBox {
    pub fn max_width(px: u32, child: impl Widget + 'static) -> Self {
        Self {
            max_width: px,
            child: lazy(child),
        }
    }
}

impl Widget for ConstrainedBox {
    fn into_view(self) -> View {
        el("div")
            .class("nur-box")
            .style("width", "100%")
            .style("max-width", format!("{}px", self.max_width))
            .style("margin-inline", "auto")
            .child((self.child)())
            .into_view()
    }
}

/// Universal quti: chekinish, fon, burchak, chegara, o'lcham.
#[derive(Default)]
pub struct Container {
    padding: Option<EdgeInsets>,
    margin: Option<EdgeInsets>,
    color: Option<Color>,
    border: Option<Color>,
    radius: Option<u32>,
    width: Option<u32>,
    height: Option<u32>,
    child: Option<Child>,
}

impl Container {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn padding(mut self, insets: EdgeInsets) -> Self {
        self.padding = Some(insets);
        self
    }

    pub fn margin(mut self, insets: EdgeInsets) -> Self {
        self.margin = Some(insets);
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn border(mut self, color: Color) -> Self {
        self.border = Some(color);
        self
    }

    pub fn radius(mut self, px: u32) -> Self {
        self.radius = Some(px);
        self
    }

    pub fn width(mut self, px: u32) -> Self {
        self.width = Some(px);
        self
    }

    pub fn height(mut self, px: u32) -> Self {
        self.height = Some(px);
        self
    }

    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(lazy(child));
        self
    }
}

impl Widget for Container {
    fn into_view(self) -> View {
        let mut root = el("div").class("nur-box");
        if let Some(p) = self.padding {
            root = root.style("padding", p.css());
        }
        if let Some(m) = self.margin {
            root = root.style("margin", m.css());
        }
        if let Some(c) = &self.color {
            root = root.style("background", c.css());
        }
        if let Some(c) = &self.border {
            root = root.style("border", format!("1px solid {}", c.css()));
        }
        if let Some(r) = self.radius {
            root = root.style("border-radius", format!("{r}px"));
        }
        if let Some(w) = self.width {
            root = root.style("width", format!("{w}px"));
        }
        if let Some(h) = self.height {
            root = root.style("height", format!("{h}px"));
        }
        if let Some(child) = self.child {
            root = root.child(child());
        }
        root.into_view()
    }
}
