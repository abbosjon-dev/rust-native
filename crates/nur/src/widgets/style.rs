//! Uslub turlari: rang, chekinish, tekislash.

use std::borrow::Cow;

/// Rang. Mavzu ranglari (`Color::PRIMARY` ...) yorug'/qorong'i rejimga o'zi moslashadi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Color(Cow<'static, str>);

impl Color {
    pub const PRIMARY: Color = Color::var("var(--nur-primary)");
    pub const ON_PRIMARY: Color = Color::var("var(--nur-on-primary)");
    pub const PRIMARY_SOFT: Color = Color::var("var(--nur-primary-soft)");
    pub const BACKGROUND: Color = Color::var("var(--nur-bg)");
    pub const SURFACE: Color = Color::var("var(--nur-surface)");
    pub const SURFACE_VARIANT: Color = Color::var("var(--nur-surface-2)");
    pub const TEXT: Color = Color::var("var(--nur-text)");
    pub const MUTED: Color = Color::var("var(--nur-muted)");
    pub const OUTLINE: Color = Color::var("var(--nur-outline)");
    pub const ERROR: Color = Color::var("var(--nur-error)");
    pub const SUCCESS: Color = Color::var("var(--nur-success)");
    pub const TRANSPARENT: Color = Color::var("transparent");
    pub const WHITE: Color = Color::var("#ffffff");
    pub const BLACK: Color = Color::var("#000000");

    const fn var(css: &'static str) -> Color {
        Color(Cow::Borrowed(css))
    }

    /// `Color::hex("#5b5bd6")`
    pub fn hex(hex: &str) -> Color {
        let ok = hex.starts_with('#')
            && matches!(hex.len(), 4 | 5 | 7 | 9)
            && hex[1..].chars().all(|c| c.is_ascii_hexdigit());
        assert!(ok, "nur: noto'g'ri hex rang: {hex:?}");
        Color(Cow::Owned(hex.to_owned()))
    }

    pub fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color(Cow::Owned(format!("rgb({r} {g} {b})")))
    }

    /// `alpha`: 0.0 – 1.0
    pub fn rgba(r: u8, g: u8, b: u8, alpha: f32) -> Color {
        Color(Cow::Owned(format!("rgb({r} {g} {b} / {})", percent(alpha))))
    }

    pub fn css(&self) -> &str {
        &self.0
    }
}

/// Ichki/tashqi chekinish (px).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EdgeInsets {
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
    pub left: u32,
}

impl EdgeInsets {
    pub const ZERO: EdgeInsets = EdgeInsets::all(0);

    pub const fn all(v: u32) -> Self {
        Self {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }

    pub const fn symmetric(horizontal: u32, vertical: u32) -> Self {
        Self {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }

    pub const fn horizontal(v: u32) -> Self {
        Self::symmetric(v, 0)
    }

    pub const fn vertical(v: u32) -> Self {
        Self::symmetric(0, v)
    }

    /// Chap, yuqori, o'ng, past.
    pub const fn ltrb(left: u32, top: u32, right: u32, bottom: u32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    pub fn css(&self) -> String {
        format!(
            "{}px {}px {}px {}px",
            self.top, self.right, self.bottom, self.left
        )
    }
}

/// Asosiy o'q bo'yicha joylashuv (Column'da vertikal, Row'da gorizontal).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MainAxisAlignment {
    #[default]
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

impl MainAxisAlignment {
    pub(crate) fn css(self) -> &'static str {
        match self {
            Self::Start => "flex-start",
            Self::Center => "center",
            Self::End => "flex-end",
            Self::SpaceBetween => "space-between",
            Self::SpaceAround => "space-around",
            Self::SpaceEvenly => "space-evenly",
        }
    }
}

/// Ko'ndalang o'q bo'yicha joylashuv.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossAxisAlignment {
    Start,
    Center,
    End,
    Stretch,
    Baseline,
}

impl CrossAxisAlignment {
    pub(crate) fn css(self) -> &'static str {
        match self {
            Self::Start => "flex-start",
            Self::Center => "center",
            Self::End => "flex-end",
            Self::Stretch => "stretch",
            Self::Baseline => "baseline",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    Start,
    Center,
    End,
}

impl TextAlign {
    pub(crate) fn css(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Center => "center",
            Self::End => "end",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontWeight {
    Normal,
    Medium,
    SemiBold,
    Bold,
}

impl FontWeight {
    pub(crate) fn css(self) -> &'static str {
        match self {
            Self::Normal => "400",
            Self::Medium => "500",
            Self::SemiBold => "600",
            Self::Bold => "700",
        }
    }
}

/// 0.0 – 1.0 ulushni `"12.34%"` ko'rinishiga keltiradi.
///
/// Butun sonlar bilan hisoblanadi: `f32` ni `format!` qilish WebAssembly
/// fayliga ~17 KB suzuvchi nuqta formatlash kodini qo'shib yuborardi.
pub(crate) fn percent(fraction: f32) -> String {
    let fraction = if fraction.is_nan() {
        0.0
    } else {
        fraction.clamp(0.0, 1.0)
    };
    let hundredths = (fraction * 10_000.0 + 0.5) as u32;
    format!("{}.{:02}%", hundredths / 100, hundredths % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_without_float_formatting() {
        assert_eq!(percent(0.0), "0.00%");
        assert_eq!(percent(0.5), "50.00%");
        assert_eq!(percent(2.0 / 3.0), "66.67%");
        assert_eq!(percent(1.5), "100.00%");
        assert_eq!(percent(f32::NAN), "0.00%");
        assert_eq!(Color::rgba(1, 2, 3, 0.25).css(), "rgb(1 2 3 / 25.00%)");
    }
}
