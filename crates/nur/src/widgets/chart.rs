//! Ustunli grafik — bitta ma'lumot qatori uchun (masalan, kunlar bo'yicha son).
//!
//! ```ignore
//! BarChart::new(move || {
//!     week.get().into_iter().map(|(day, n)| Bar::new(day_label(&day), n)).collect()
//! })
//! .semantic_label("So'nggi 7 kunda bajarilgan vazifalar")
//! .value_text(|n| format!("{n} ta"))
//! ```
//!
//! Qoidalar (o'qilishi oson va ochiq grafik uchun):
//! - bitta rang (asosiy rang), ustunlar ≤ 24px, faqat ustki uchi yumaloq,
//!   bitta asos chizig'i; legend yo'q — qator bitta;
//! - raqam faqat ajratilgan va eng katta ustun ustida, qolganlari — tooltip'da
//!   (sichqoncha ustiga kelganda yoki Tab bilan fokusda);
//! - matn hech qachon ma'lumot rangida emas;
//! - "Jadval" tugmasi xuddi shu ma'lumotni jadval ko'rinishida ko'rsatadi.

use std::rc::Rc;

use crate::flow::dynamic;
use crate::reactive::signal;
use crate::view::{View, Widget, el, text};

/// Bitta ustun.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bar {
    /// O'q ostidagi qisqa nom ("Du").
    pub label: String,
    pub value: u32,
    /// Tooltip va jadvaldagi to'liq nom ("Dushanba, 7-dekabr"). Bo'sh — `label`.
    pub detail: String,
    /// Ajratilgan ustun (masalan, bugun): nomi qalin, qiymati doim ko'rinadi.
    pub highlight: bool,
}

impl Bar {
    pub fn new(label: impl Into<String>, value: u32) -> Self {
        Self {
            label: label.into(),
            value,
            detail: String::new(),
            highlight: false,
        }
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    pub fn highlight(mut self, on: bool) -> Self {
        self.highlight = on;
        self
    }

    fn name(&self) -> &str {
        if self.detail.is_empty() {
            &self.label
        } else {
            &self.detail
        }
    }
}

type Data = Rc<dyn Fn() -> Vec<Bar>>;
type ValueText = Rc<dyn Fn(u32) -> String>;

pub struct BarChart {
    data: Data,
    height: u32,
    label: String,
    value_text: ValueText,
}

impl BarChart {
    pub fn new(data: impl Fn() -> Vec<Bar> + 'static) -> Self {
        Self {
            data: Rc::new(data),
            height: 140,
            label: String::new(),
            value_text: Rc::new(|n| n.to_string()),
        }
    }

    /// Chizma maydonining balandligi (px), standart 140.
    pub fn height(mut self, px: u32) -> Self {
        self.height = px;
        self
    }

    /// Grafik nima haqida — ekran o'quvchilar va jadval sarlavhasi uchun.
    pub fn semantic_label(mut self, label: &str) -> Self {
        self.label = label.to_owned();
        self
    }

    /// Qiymat matni: `|n| format!("{n} ta")`.
    pub fn value_text(mut self, f: impl Fn(u32) -> String + 'static) -> Self {
        self.value_text = Rc::new(f);
        self
    }
}

impl Widget for BarChart {
    fn into_view(self) -> View {
        let Self {
            data,
            height,
            label,
            value_text,
        } = self;
        let as_table = signal(false);
        let caption = label.clone();

        // Bir necha ustun — kalitli ro'yxat shart emas: ma'lumot yoki ko'rinish
        // o'zgarganda blok butunlay qayta chiziladi (wasm'da eng arzon yo'l).
        let body = dynamic(move || {
            let bars = data();
            if as_table.get() {
                table(&bars, &*value_text, &caption)
            } else {
                plot(&bars, &*value_text, height)
            }
        });

        el("figure")
            .class("nur-chart")
            .aria_label(label.as_str())
            .child(body)
            .child(
                el("button")
                    .attr("type", "button")
                    .class("nur-chart__switch")
                    .attr("aria-pressed", move || as_table.get().to_string())
                    .on_click(move || as_table.update(|t| *t = !*t))
                    .child(text(
                        move || {
                            if as_table.get() { "Grafik" } else { "Jadval" }
                        },
                    )),
            )
            .into_view()
    }
}

fn plot(bars: &[Bar], value_text: &dyn Fn(u32) -> String, height: u32) -> View {
    let max = bars.iter().map(|b| b.value).max().unwrap_or(0);
    let mut plot = el("div")
        .class("nur-chart__plot")
        .style("height", format!("{height}px"));
    for bar in bars {
        let value = value_text(bar.value);
        let percent = if max == 0 {
            0
        } else {
            u64::from(bar.value) * 100 / u64::from(max)
        };
        let mut col = el("div")
            .class("nur-chart__col")
            .attr("tabindex", "0")
            .attr("role", "img")
            .aria_label(format!("{}: {value}", bar.name()));
        if bar.highlight {
            col = col.class("is-highlight");
        }
        // Raqam faqat ajratilgan va eng katta ustunda — qolganlari tooltip'da.
        if bar.value > 0 && (bar.highlight || bar.value == max) {
            col = col.child(el("span").class("nur-chart__value").child(value.clone()));
        }
        plot = plot.child(
            col.child(
                el("div")
                    .class("nur-chart__bar")
                    .style("height", format!("{percent}%")),
            )
            .child(
                el("span")
                    .class("nur-chart__label")
                    .child(bar.label.clone()),
            )
            .child(
                el("span")
                    .class("nur-chart__tip")
                    .attr("aria-hidden", "true")
                    .child(el("strong").child(value))
                    .child(el("span").child(bar.name().to_owned())),
            ),
        );
    }
    plot.into_view()
}

fn table(bars: &[Bar], value_text: &dyn Fn(u32) -> String, caption: &str) -> View {
    let mut table = el("table").class("nur-chart__table");
    if !caption.is_empty() {
        table = table.child(el("caption").child(caption.to_owned()));
    }
    for bar in bars {
        let mut row = el("tr");
        if bar.highlight {
            row = row.class("is-highlight");
        }
        table = table.child(
            row.child(el("th").attr("scope", "row").child(bar.name().to_owned()))
                .child(el("td").child(value_text(bar.value))),
        );
    }
    table.into_view()
}
