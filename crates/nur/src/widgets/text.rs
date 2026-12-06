//! Matn widgeti.

use super::style::{Color, FontWeight, TextAlign};
use crate::view::{BoolProp, IntoBool, IntoProp, Prop, View, Widget, el, text};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Variant {
    Display,
    Headline,
    Title,
    Body,
    Label,
    Caption,
}

impl Variant {
    fn class(self) -> &'static str {
        match self {
            Variant::Display => "nur-text--display",
            Variant::Headline => "nur-text--headline",
            Variant::Title => "nur-text--title",
            Variant::Body => "nur-text--body",
            Variant::Label => "nur-text--label",
            Variant::Caption => "nur-text--caption",
        }
    }
}

/// Matn. Statik: `Text::new("Salom")`, reaktiv: `Text::new(move || count.get())`.
pub struct Text {
    content: Prop,
    variant: Variant,
    weight: Option<FontWeight>,
    color: Option<Color>,
    align: Option<TextAlign>,
    strike: Option<BoolProp>,
    single_line: bool,
}

impl Text {
    pub fn new(content: impl IntoProp) -> Self {
        Self {
            content: content.into_prop(),
            variant: Variant::Body,
            weight: None,
            color: None,
            align: None,
            strike: None,
            single_line: false,
        }
    }

    /// Eng katta sarlavha.
    pub fn display(mut self) -> Self {
        self.variant = Variant::Display;
        self
    }

    pub fn headline(mut self) -> Self {
        self.variant = Variant::Headline;
        self
    }

    pub fn title(mut self) -> Self {
        self.variant = Variant::Title;
        self
    }

    pub fn label(mut self) -> Self {
        self.variant = Variant::Label;
        self
    }

    /// Kichik, xira izoh matni.
    pub fn caption(mut self) -> Self {
        self.variant = Variant::Caption;
        self
    }

    pub fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = Some(weight);
        self
    }

    pub fn bold(self) -> Self {
        self.weight(FontWeight::Bold)
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn muted(self) -> Self {
        self.color(Color::MUTED)
    }

    pub fn align(mut self, align: TextAlign) -> Self {
        self.align = Some(align);
        self
    }

    /// Ustidan chizilgan (bajarilgan) matn.
    pub fn strikethrough(mut self, on: impl IntoBool) -> Self {
        self.strike = Some(on.into_bool());
        self
    }

    /// Bitta qatorga sig'masa "…" bilan qisqartiriladi.
    pub fn single_line(mut self) -> Self {
        self.single_line = true;
        self
    }
}

impl Widget for Text {
    fn into_view(self) -> View {
        let tag = match self.variant {
            Variant::Display | Variant::Headline => "h1",
            Variant::Title => "h2",
            _ => "span",
        };
        let mut root = el(tag).class("nur-text").class(self.variant.class());
        if let Some(w) = self.weight {
            root = root.style("font-weight", w.css());
        }
        if let Some(c) = &self.color {
            root = root.style("color", c.css());
        }
        if let Some(a) = self.align {
            root = root.style("text-align", a.css());
        }
        if self.single_line {
            root = root.class("nur-text--ellipsis");
        }
        match self.strike {
            Some(BoolProp::Static(true)) => root = root.class("nur-text--strike"),
            Some(BoolProp::Dynamic(f)) => root = root.class_if("nur-text--strike", f),
            _ => {}
        }
        root.child(text(self.content)).into_view()
    }
}
