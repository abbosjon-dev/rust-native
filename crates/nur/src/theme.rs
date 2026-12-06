//! # Mavzu (Theme)
//!
//! Ranglar va o'lchamlar Rust'da beriladi va CSS o'zgaruvchilariga aylantiriladi.
//! Yorug' va qorong'i rejim tizim sozlamasiga qarab avtomatik almashadi.

use std::fmt::Write;

/// Bitta rejim uchun ranglar to'plami.
#[derive(Clone, Debug)]
pub struct Palette {
    pub bg: &'static str,
    pub surface: &'static str,
    pub surface_2: &'static str,
    pub text: &'static str,
    pub muted: &'static str,
    pub border: &'static str,
    pub accent: &'static str,
    pub accent_text: &'static str,
    pub accent_soft: &'static str,
    pub danger: &'static str,
    pub danger_soft: &'static str,
    pub success: &'static str,
}

impl Palette {
    pub const LIGHT: Palette = Palette {
        bg: "#f5f6f8",
        surface: "#ffffff",
        surface_2: "#eef0f3",
        text: "#15171b",
        muted: "#6a717d",
        border: "#e2e5ea",
        accent: "#5b5bd6",
        accent_text: "#ffffff",
        accent_soft: "rgb(91 91 214 / 0.14)",
        danger: "#dc3e42",
        danger_soft: "rgb(220 62 66 / 0.10)",
        success: "#2b9a66",
    };

    pub const DARK: Palette = Palette {
        bg: "#0f1013",
        surface: "#17191d",
        surface_2: "#202329",
        text: "#eceef1",
        muted: "#9aa1ac",
        border: "#2a2e35",
        accent: "#8282f5",
        accent_text: "#ffffff",
        accent_soft: "rgb(130 130 245 / 0.18)",
        danger: "#f2555a",
        danger_soft: "rgb(242 85 90 / 0.14)",
        success: "#3dd68c",
    };

    fn write_vars(&self, out: &mut String) {
        let vars = [
            ("bg", self.bg),
            ("surface", self.surface),
            ("surface-2", self.surface_2),
            ("text", self.text),
            ("muted", self.muted),
            ("border", self.border),
            ("accent", self.accent),
            ("accent-text", self.accent_text),
            ("accent-soft", self.accent_soft),
            ("danger", self.danger),
            ("danger-soft", self.danger_soft),
            ("success", self.success),
        ];
        for (name, value) in vars {
            let _ = write!(out, "--nur-{name}:{value};");
        }
    }
}

#[derive(Clone, Debug)]
pub struct Theme {
    pub light: Palette,
    pub dark: Palette,
    /// Burchaklar radiusi (px).
    pub radius: u32,
    pub font: &'static str,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            light: Palette::LIGHT,
            dark: Palette::DARK,
            radius: 10,
            font: "system-ui, -apple-system, \"Segoe UI\", Roboto, \"Helvetica Neue\", sans-serif",
        }
    }
}

impl Theme {
    /// To'liq CSS: o'zgaruvchilar + komponent uslublari.
    pub fn css(&self) -> String {
        let mut out = String::with_capacity(BASE_CSS.len() + 1024);
        out.push_str(":root{color-scheme:light dark;");
        self.light.write_vars(&mut out);
        let _ = write!(
            out,
            "--nur-radius:{}px;--nur-font:{};}}",
            self.radius, self.font
        );
        out.push_str("@media (prefers-color-scheme: dark){:root{");
        self.dark.write_vars(&mut out);
        out.push_str("}}");
        out.push_str(BASE_CSS);
        out
    }
}

const BASE_CSS: &str = r#"
*,*::before,*::after{box-sizing:border-box}
html,body{margin:0;min-height:100%;background:var(--nur-bg);color:var(--nur-text);font:15px/1.5 var(--nur-font);-webkit-font-smoothing:antialiased;-webkit-tap-highlight-color:transparent;text-rendering:optimizeLegibility}
nur-r{display:contents}
.nur-col{display:flex;flex-direction:column;min-width:0}
.nur-row{display:flex;flex-direction:row;align-items:center;min-width:0}
.nur-h1{margin:0;font-size:2.25rem;line-height:1.1;letter-spacing:-.025em;font-weight:750}
.nur-h2{margin:0;font-size:1.25rem;line-height:1.3;font-weight:650}
.nur-p{margin:0}
.nur-muted{color:var(--nur-muted);font-size:.875rem}
.nur-divider{height:1px;margin:0;border:0;background:var(--nur-border)}
.nur-card{background:var(--nur-surface);border:1px solid var(--nur-border);border-radius:calc(var(--nur-radius) + 6px);box-shadow:0 1px 2px rgb(0 0 0/.04),0 16px 40px -20px rgb(0 0 0/.18);overflow:hidden}
.nur-btn{display:inline-flex;align-items:center;justify-content:center;gap:6px;min-height:40px;padding:0 16px;border:1px solid var(--nur-border);border-radius:var(--nur-radius);background:var(--nur-surface);color:var(--nur-text);font:inherit;font-weight:600;line-height:1;white-space:nowrap;cursor:pointer;user-select:none;transition:background-color .15s,border-color .15s,color .15s,filter .15s,transform .06s}
.nur-btn:hover{background:var(--nur-surface-2)}
.nur-btn:active{transform:translateY(1px)}
.nur-btn:disabled{opacity:.45;cursor:default;transform:none;background:transparent}
.nur-btn--primary{background:var(--nur-accent);border-color:var(--nur-accent);color:var(--nur-accent-text)}
.nur-btn--primary:hover{background:var(--nur-accent);filter:brightness(1.08)}
.nur-btn--ghost{background:transparent;border-color:transparent;color:var(--nur-muted)}
.nur-btn--ghost:hover{background:var(--nur-surface-2);color:var(--nur-text)}
.nur-btn--danger:hover{background:var(--nur-danger-soft);color:var(--nur-danger)}
.nur-btn--sm{min-height:32px;padding:0 10px;font-size:.875rem}
.nur-btn--icon{width:40px;padding:0;font-size:1.25rem}
.nur-btn--icon.nur-btn--sm{width:32px}
.nur-input{flex:1 1 auto;min-width:0;min-height:40px;padding:0 12px;border:1px solid var(--nur-border);border-radius:var(--nur-radius);background:var(--nur-bg);color:inherit;font:inherit;outline:none;transition:border-color .15s,box-shadow .15s}
.nur-input::placeholder{color:var(--nur-muted)}
.nur-input:focus{border-color:var(--nur-accent);box-shadow:0 0 0 3px var(--nur-accent-soft)}
.nur-check{appearance:none;-webkit-appearance:none;flex-shrink:0;width:22px;height:22px;margin:0;border:2px solid var(--nur-border);border-radius:7px;background:transparent center/14px no-repeat;cursor:pointer;transition:background-color .15s,border-color .15s}
.nur-check:hover{border-color:var(--nur-success)}
.nur-check:checked{border-color:var(--nur-success);background-color:var(--nur-success);background-image:url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'%3E%3Cpath d='M3.5 8.5l3 3 6-7' fill='none' stroke='white' stroke-width='2.4' stroke-linecap='round' stroke-linejoin='round'/%3E%3C/svg%3E")}
.nur-seg{display:inline-flex;gap:2px;padding:3px;border-radius:var(--nur-radius);background:var(--nur-surface-2)}
.nur-seg__item{border:0;background:transparent;color:var(--nur-muted);font:inherit;font-size:.875rem;font-weight:600;padding:6px 12px;border-radius:calc(var(--nur-radius) - 3px);cursor:pointer;transition:background-color .15s,color .15s}
.nur-seg__item:hover{color:var(--nur-text)}
.nur-seg__item.is-active{background:var(--nur-surface);color:var(--nur-text);box-shadow:0 1px 3px rgb(0 0 0/.12)}
.nur-badge{display:inline-flex;align-items:center;padding:2px 8px;border-radius:999px;background:var(--nur-accent-soft);color:var(--nur-accent);font-size:.75rem;font-weight:700}
.nur-alert{padding:10px 16px;background:var(--nur-danger-soft);color:var(--nur-danger);font-size:.875rem}
.nur-empty{padding:40px 16px;text-align:center;align-items:center}
.nur-btn:focus-visible,.nur-check:focus-visible,.nur-seg__item:focus-visible{outline:2px solid var(--nur-accent);outline-offset:2px}
@media (max-width:560px){.nur-m-full{order:-1;flex-basis:100%}.nur-seg.nur-m-full>*{flex:1}}
@media (prefers-reduced-motion:reduce){*{transition:none!important}}
"#;
