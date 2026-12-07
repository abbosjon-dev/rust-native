//! Belgilar (ikonkalar). Har bir belgi — 24×24 o'lchamli SVG chizig'i (path),
//! Nur uchun qo'lda chizilgan. Rang `currentColor` dan olinadi.

use super::style::Color;
use crate::view::{Prop, View, Widget, el};

/// Belgi ma'lumoti: 24×24 maydondagi SVG `path` (chiziqli uslub).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IconData(pub &'static str);

impl IconData {
    /// CSS `mask-image` uchun data-URL.
    fn css_url(self) -> String {
        format!(
            "url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='black' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='{}'/%3E%3C/svg%3E\")",
            self.0
        )
    }
}

/// Tayyor belgilar to'plami.
pub struct Icons;

impl Icons {
    pub const ADD: IconData = IconData("M12 5v14M5 12h14");
    pub const CLOSE: IconData = IconData("M6 6l12 12M18 6L6 18");
    pub const CHECK: IconData = IconData("M5 12.5l4.5 4.5L19 7");
    pub const CHECK_CIRCLE: IconData =
        IconData("M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18zM8.5 12.5l2.5 2.5l4.5-5");
    pub const CIRCLE: IconData = IconData("M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18z");
    pub const DELETE: IconData =
        IconData("M4 7h16M10 11v6M14 11v6M6 7l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12M9 7V4h6v3");
    pub const EDIT: IconData = IconData("M4 20h4L19 9l-4-4L4 16v4zM13.5 6.5l4 4");
    pub const SEARCH: IconData = IconData("M11 4a7 7 0 1 0 0 14a7 7 0 1 0 0-14zM20 20l-4-4");
    pub const MENU: IconData = IconData("M4 6h16M4 12h16M4 18h16");
    pub const MORE: IconData = IconData("M12 5h.01M12 12h.01M12 19h.01");
    pub const UNDO: IconData = IconData("M9 14L4 9l5-5M4 9h10a6 6 0 0 1 0 12h-3");
    pub const CHECKLIST: IconData =
        IconData("M10 6h10M10 12h10M10 18h10M4 6l1 1l2-2M4 12l1 1l2-2M4 18l1 1l2-2");
    pub const SWEEP: IconData = IconData("M4 7h16M7 12h10M10 17h4");
    pub const SUN: IconData = IconData(
        "M12 8a4 4 0 1 0 0 8a4 4 0 1 0 0-8zM12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4",
    );
    pub const MOON: IconData = IconData("M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z");
    pub const CONTRAST: IconData =
        IconData("M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18zM12 3v18M12 8h4.5M12 12h6M12 16h4.5");
    pub const INBOX: IconData = IconData("M3 13l3-8h12l3 8v6H3zM3 13h5l1.5 3h5L16 13h5");
    pub const CHART: IconData = IconData("M5 20V11M12 20V5M19 20v-6M3 20h18");
    pub const ARROW_BACK: IconData = IconData("M19 12H5M11 6l-6 6l6 6");
    pub const CHEVRON_RIGHT: IconData = IconData("M9 6l6 6l-6 6");
    pub const SORT: IconData = IconData("M7 4v16M4 17l3 3l3-3M13 6h8M13 12h6M13 18h4");
    pub const DOWNLOAD: IconData = IconData("M12 4v11M7 10l5 5l5-5M5 20h14");
    pub const UPLOAD: IconData = IconData("M12 15V4M7 9l5-5l5 5M5 20h14");
    pub const DRAG: IconData = IconData("M9 6h.01M15 6h.01M9 12h.01M15 12h.01M9 18h.01M15 18h.01");
    pub const REPEAT: IconData =
        IconData("M17 3l3 3l-3 3M20 6H8a4 4 0 0 0-4 4v1M7 21l-3-3l3-3M4 18h12a4 4 0 0 0 4-4v-1");
    pub const EXPAND_MORE: IconData = IconData("M6 9l6 6l6-6");
    pub const FLAG: IconData = IconData("M5 21V4M5 4h11l-2 4l2 4H5");
    pub const INFO: IconData = IconData("M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18zM12 11v5M12 8h.01");
    pub const WARNING: IconData = IconData("M12 4L2.5 20h19zM12 10v4M12 17h.01");
    pub const CALENDAR: IconData = IconData(
        "M5 5h14a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1zM4 10h16M8 3v4M16 3v4",
    );
    pub const STAR: IconData = IconData(
        "M12 3.5l2.6 5.3l5.9.9l-4.25 4.1l1 5.85L12 16.9l-5.25 2.75l1-5.85L3.5 9.7l5.9-.9z",
    );
}

/// Statik yoki reaktiv belgi.
pub trait IntoIcon {
    fn into_icon(self) -> Prop;
}

impl IntoIcon for IconData {
    fn into_icon(self) -> Prop {
        Prop::Static(self.css_url())
    }
}

impl<F: Fn() -> IconData + 'static> IntoIcon for F {
    fn into_icon(self) -> Prop {
        Prop::Dynamic(Box::new(move || self().css_url()))
    }
}

/// Belgi widgeti: `Icon::new(Icons::ADD).size(20).color(Color::PRIMARY)`.
pub struct Icon {
    data: Prop,
    size: Option<u32>,
    color: Option<Color>,
}

impl Icon {
    pub fn new(icon: impl IntoIcon) -> Self {
        Self {
            data: icon.into_icon(),
            size: None,
            color: None,
        }
    }

    pub fn size(mut self, px: u32) -> Self {
        self.size = Some(px);
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

impl Widget for Icon {
    fn into_view(self) -> View {
        let mut root = el("span")
            .class("nur-icon")
            .attr("aria-hidden", "true")
            .style("--nur-i", self.data);
        if let Some(px) = self.size {
            let px = format!("{px}px");
            root = root.style("width", px.clone()).style("height", px);
        }
        if let Some(c) = &self.color {
            root = root.style("color", c.css());
        }
        root.into_view()
    }
}
