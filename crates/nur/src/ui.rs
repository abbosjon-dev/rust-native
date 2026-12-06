//! # Nur UI komponentlari
//!
//! Tayyor, mavzuga (theme) bog'langan komponentlar va joylashuv (layout) modifikatorlari.
//! Ko'rinish [`crate::theme::Theme`] dagi CSS o'zgaruvchilaridan olinadi.

use crate::reactive::Signal;
use crate::view::{El, IntoBool, IntoView, el};

// ───────────────────────────── Joylashuv ─────────────────────────────

/// Elementlarni ustma-ust (vertikal) joylashtiradi.
pub fn col() -> El {
    el("div").class("nur-col")
}

/// Elementlarni yonma-yon (gorizontal) joylashtiradi.
pub fn row() -> El {
    el("div").class("nur-row")
}

pub fn div() -> El {
    el("div")
}

pub fn span(content: impl IntoView) -> El {
    el("span").child(content)
}

/// Bo'sh joyni egallab, qo'shnilarni chetga suradi.
pub fn spacer() -> El {
    el("div").style("flex", "1")
}

pub fn divider() -> El {
    el("hr").class("nur-divider")
}

fn px(n: u32) -> String {
    format!("{n}px")
}

impl El {
    /// Bolalar orasidagi masofa.
    pub fn gap(self, n: u32) -> Self {
        self.style("gap", px(n))
    }

    /// Ichki chekinish (har tomondan).
    pub fn pad(self, n: u32) -> Self {
        self.style("padding", px(n))
    }

    /// Ichki chekinish: gorizontal va vertikal.
    pub fn pad_xy(self, x: u32, y: u32) -> Self {
        self.style("padding", format!("{y}px {x}px"))
    }

    /// Bo'sh joyni egallaydi.
    pub fn grow(self) -> Self {
        self.style("flex", "1 1 0").style("min-width", "0")
    }

    pub fn wrap(self) -> Self {
        self.style("flex-wrap", "wrap")
    }

    pub fn align_center(self) -> Self {
        self.style("align-items", "center")
    }

    pub fn justify_between(self) -> Self {
        self.style("justify-content", "space-between")
    }

    pub fn max_width(self, n: u32) -> Self {
        self.style("max-width", px(n)).style("width", "100%")
    }

    /// Gorizontal markazlash.
    pub fn center_x(self) -> Self {
        self.style("margin-inline", "auto")
    }

    pub fn text_center(self) -> Self {
        self.style("text-align", "center")
    }

    /// Tor ekranda (≤ 560px) birinchi bo'lib, to'liq kenglikda chiqadi.
    pub fn full_on_mobile(self) -> Self {
        self.class("nur-m-full")
    }

    pub fn border_bottom(self) -> Self {
        self.style("border-bottom", "1px solid var(--nur-border)")
    }

    // ───────── Tugma variantlari ─────────

    /// Asosiy harakat tugmasi.
    pub fn primary(self) -> Self {
        self.class("nur-btn--primary")
    }

    /// Fonsiz, yengil tugma.
    pub fn ghost(self) -> Self {
        self.class("nur-btn--ghost")
    }

    /// Xavfli harakat (o'chirish).
    pub fn danger(self) -> Self {
        self.class("nur-btn--danger")
    }

    pub fn small(self) -> Self {
        self.class("nur-btn--sm")
    }

    /// Kvadrat, faqat belgi uchun.
    pub fn icon(self) -> Self {
        self.class("nur-btn--icon")
    }
}

// ───────────────────────────── Matn ─────────────────────────────

pub fn h1(content: impl IntoView) -> El {
    el("h1").class("nur-h1").child(content)
}

pub fn h2(content: impl IntoView) -> El {
    el("h2").class("nur-h2").child(content)
}

pub fn p(content: impl IntoView) -> El {
    el("p").class("nur-p").child(content)
}

/// Ikkinchi darajali (xira) matn.
pub fn muted(content: impl IntoView) -> El {
    el("span").class("nur-muted").child(content)
}

pub fn badge(content: impl IntoView) -> El {
    el("span").class("nur-badge").child(content)
}

// ───────────────────────────── Boshqaruv elementlari ─────────────────────────────

pub fn button(label: impl IntoView) -> El {
    el("button")
        .class("nur-btn")
        .attr("type", "button")
        .child(label)
}

/// Signalga ikki tomonlama bog'langan matn maydoni.
pub fn text_input(value: Signal<String>) -> El {
    el("input")
        .class("nur-input")
        .attr("type", "text")
        .attr("autocomplete", "off")
        .prop("value", move || value.get())
        .on_input(move |v| value.set(v))
}

/// Checkbox. Holat o'zgarishini `.on_toggle(|checked| ...)` bilan tinglang.
pub fn checkbox(checked: impl IntoBool) -> El {
    el("input")
        .class("nur-check")
        .attr("type", "checkbox")
        .bool_prop("checked", checked)
}

/// Bir nechta variantdan bittasini tanlash (tablar).
pub fn segmented<T: Copy + PartialEq + 'static>(options: &[(T, &str)], selected: Signal<T>) -> El {
    let mut root = el("div").class("nur-seg").attr("role", "tablist");
    for &(value, label) in options {
        root = root.child(
            el("button")
                .class("nur-seg__item")
                .attr("type", "button")
                .attr("role", "tab")
                .class_if("is-active", move || selected.get() == value)
                .attr("aria-selected", move || selected.get() == value)
                .on_click(move || selected.set(value))
                .child(label),
        );
    }
    root
}

// ───────────────────────────── Konteynerlar ─────────────────────────────

pub fn card() -> El {
    el("section").class("nur-card")
}

/// Xato yoki ogohlantirish xabari.
pub fn alert(content: impl IntoView) -> El {
    el("div")
        .class("nur-alert")
        .attr("role", "alert")
        .child(content)
}

/// Bo'sh holat: sarlavha va izoh.
pub fn empty_state(title: impl IntoView, hint: impl IntoView) -> El {
    col()
        .class("nur-empty")
        .gap(4)
        .child(el("strong").child(title))
        .child(muted(hint))
}
