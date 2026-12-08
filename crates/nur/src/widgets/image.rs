//! Rasm: `Image::new("rasm.png")` — fayl yo'li, URL yoki `data:` URL.
//!
//! ```ignore
//! Image::new("avatar.png").size(48.0, 48.0).fit(BoxFit::Cover).radius(24.0)
//! ```

use crate::view::{IntoProp, Prop, View, Widget, el};

/// Rasmning o'z qutisiga joylashishi (Flutter `BoxFit`, CSS `object-fit`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BoxFit {
    /// Qutini to'liq to'ldiradi (nisbat buzilishi mumkin).
    #[default]
    Fill,
    /// Butunlay ko'rinadi, nisbat saqlanadi (chetlarda bo'sh joy).
    Contain,
    /// Qutini qoplaydi, nisbat saqlanadi (ortiqchasi kesiladi).
    Cover,
    /// Tabiiy o'lchamda.
    None,
    /// `Contain`, lekin tabiiy o'lchamdan kattalashtirmaydi.
    ScaleDown,
}

impl BoxFit {
    fn css(self) -> &'static str {
        match self {
            BoxFit::Fill => "fill",
            BoxFit::Contain => "contain",
            BoxFit::Cover => "cover",
            BoxFit::None => "none",
            BoxFit::ScaleDown => "scale-down",
        }
    }
}

pub struct Image {
    src: Prop,
    alt: Option<String>,
    width: Option<f32>,
    height: Option<f32>,
    fit: BoxFit,
    radius: f32,
}

impl Image {
    pub fn new(src: impl IntoProp) -> Self {
        Self {
            src: src.into_prop(),
            alt: None,
            width: None,
            height: None,
            fit: BoxFit::Fill,
            radius: 0.0,
        }
    }

    /// Ekran o'quvchilari uchun tavsif.
    pub fn alt(mut self, alt: &str) -> Self {
        self.alt = Some(alt.to_owned());
        self
    }

    /// Kenglik va balandlik (px). Faqat bittasi berilsa — ikkinchisi nisbatdan.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = Some(width);
        self.height = Some(height);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    pub fn fit(mut self, fit: BoxFit) -> Self {
        self.fit = fit;
        self
    }

    /// Burchaklar radiusi (px); yarmi o'lchamga teng bo'lsa — doira.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }
}

impl Widget for Image {
    fn into_view(self) -> View {
        let mut img = el("img")
            .class("nur-image")
            .attr("src", self.src)
            .attr("alt", self.alt.unwrap_or_default().as_str())
            .style("object-fit", self.fit.css());
        if let Some(w) = self.width {
            img = img.style("width", format!("{w}px"));
        }
        if let Some(h) = self.height {
            img = img.style("height", format!("{h}px"));
        }
        if self.radius > 0.0 {
            img = img.style("border-radius", format!("{}px", self.radius));
        }
        img.into_view()
    }
}
