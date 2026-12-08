//! # Mavzu (Theme)
//!
//! Ranglar Rust'da beriladi va CSS o'zgaruvchilariga aylantiriladi.
//! Rejim tizim sozlamasiga qarab o'zi almashadi yoki [`ThemeMode`] bilan
//! qo'lda tanlanadi (`Scaffold::theme_mode`).

use std::fmt::Write;

/// Yorug'/qorong'i rejim.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeMode {
    /// Qurilma sozlamasiga ergashadi.
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            ThemeMode::System => "system",
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        }
    }

    pub fn parse(s: &str) -> Option<ThemeMode> {
        match s {
            "system" => Some(ThemeMode::System),
            "light" => Some(ThemeMode::Light),
            "dark" => Some(ThemeMode::Dark),
            _ => None,
        }
    }

    /// Tizim → Yorug' → Qorong'i → Tizim ...
    pub fn next(self) -> ThemeMode {
        match self {
            ThemeMode::System => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::System,
        }
    }
}

/// Bitta rejim uchun ranglar.
#[derive(Clone, Debug)]
pub struct Palette {
    pub primary: &'static str,
    pub on_primary: &'static str,
    pub primary_soft: &'static str,
    pub background: &'static str,
    pub surface: &'static str,
    pub surface_variant: &'static str,
    pub text: &'static str,
    pub muted: &'static str,
    pub outline: &'static str,
    pub error: &'static str,
    pub error_soft: &'static str,
    pub success: &'static str,
    pub success_soft: &'static str,
    /// SnackBar foni.
    pub inverse: &'static str,
    pub on_inverse: &'static str,
    pub inverse_primary: &'static str,
}

impl Palette {
    pub const LIGHT: Palette = Palette {
        primary: "#5b5bd6",
        on_primary: "#ffffff",
        primary_soft: "rgb(91 91 214 / 0.12)",
        background: "#f5f6f9",
        surface: "#ffffff",
        surface_variant: "#eef0f4",
        text: "#16181d",
        muted: "#68707d",
        outline: "#e1e4ea",
        error: "#d93b40",
        error_soft: "rgb(217 59 64 / 0.10)",
        success: "#24935f",
        success_soft: "rgb(36 147 95 / 0.12)",
        inverse: "#1e2026",
        on_inverse: "#f1f2f5",
        inverse_primary: "#a9a9ff",
    };

    pub const DARK: Palette = Palette {
        primary: "#8b8bfa",
        on_primary: "#121327",
        primary_soft: "rgb(139 139 250 / 0.16)",
        background: "#0e0f12",
        surface: "#17191e",
        surface_variant: "#21242b",
        text: "#eceef2",
        muted: "#9ba2ae",
        outline: "#2b2f37",
        error: "#ff6b6f",
        error_soft: "rgb(255 107 111 / 0.14)",
        success: "#45d695",
        success_soft: "rgb(69 214 149 / 0.14)",
        inverse: "#eceef2",
        on_inverse: "#17191e",
        inverse_primary: "#4b4bc4",
    };

    fn write_vars(&self, out: &mut String) {
        let vars = [
            ("primary", self.primary),
            ("on-primary", self.on_primary),
            ("primary-soft", self.primary_soft),
            ("bg", self.background),
            ("surface", self.surface),
            ("surface-2", self.surface_variant),
            ("text", self.text),
            ("muted", self.muted),
            ("outline", self.outline),
            ("error", self.error),
            ("error-soft", self.error_soft),
            ("success", self.success),
            ("success-soft", self.success_soft),
            ("inverse", self.inverse),
            ("on-inverse", self.on_inverse),
            ("inverse-primary", self.inverse_primary),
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
    pub font: &'static str,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            light: Palette::LIGHT,
            dark: Palette::DARK,
            font: "system-ui, -apple-system, \"Segoe UI\", Roboto, \"Helvetica Neue\", sans-serif",
        }
    }
}

impl Theme {
    /// To'liq CSS: o'zgaruvchilar + widget uslublari.
    pub fn css(&self) -> String {
        let mut out = String::with_capacity(BASE_CSS.len() + 2048);
        let mut light = String::new();
        let mut dark = String::new();
        self.light.write_vars(&mut light);
        self.dark.write_vars(&mut dark);
        let _ = write!(
            out,
            ":root{{--nur-font:{font};{light}}}\
             @media (prefers-color-scheme:dark){{:root{{{dark}}}}}\
             [data-theme=light]{{{light}color-scheme:light}}\
             [data-theme=dark]{{{dark}color-scheme:dark}}",
            font = self.font
        );
        out.push_str(BASE_CSS);
        out
    }
}

const BASE_CSS: &str = r#"
*,*::before,*::after{box-sizing:border-box}
html,body{margin:0;min-height:100%;background:var(--nur-bg);color:var(--nur-text);font:15px/1.5 var(--nur-font);-webkit-font-smoothing:antialiased;-webkit-tap-highlight-color:transparent;text-rendering:optimizeLegibility}
:root{color-scheme:light dark}
nur-r{display:contents}

.nur-flex{display:flex;min-width:0}
.nur-box{min-width:0}
.nur-box>.nur-icon{display:block}
.nur-expanded{flex:1 1 0;min-width:0;min-height:0;display:flex;flex-direction:column}
.nur-spacer{flex:1 1 0}
.nur-center{display:flex;align-items:center;justify-content:center}

.nur-text{margin:0;font-size:.9375rem;overflow-wrap:anywhere}
.nur-text--display{font-size:2.5rem;line-height:1.1;font-weight:750;letter-spacing:-.03em}
.nur-text--headline{font-size:1.625rem;line-height:1.2;font-weight:700;letter-spacing:-.02em}
.nur-text--title{font-size:1.0625rem;line-height:1.35;font-weight:650;letter-spacing:-.005em}
.nur-text--label{font-size:.875rem;font-weight:600}
.nur-text--caption{font-size:.8125rem;color:var(--nur-muted)}
.nur-text--strike{text-decoration:line-through;text-decoration-thickness:1.5px;color:var(--nur-muted)}
.nur-text--ellipsis{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}

.nur-image{display:block;flex-shrink:0;max-width:100%}
.nur-icon{display:inline-block;flex-shrink:0;width:20px;height:20px;background:currentColor;-webkit-mask:var(--nur-i) center/contain no-repeat;mask:var(--nur-i) center/contain no-repeat}

.nur-btn{display:inline-flex;align-items:center;justify-content:center;gap:8px;min-height:40px;padding:0 20px;border:1px solid transparent;border-radius:999px;background:transparent;color:var(--nur-primary);font:inherit;font-size:.875rem;font-weight:650;letter-spacing:.01em;line-height:1;white-space:nowrap;cursor:pointer;user-select:none;-webkit-user-select:none;transition:background-color .2s,box-shadow .2s,filter .2s,transform .08s}
.nur-btn .nur-icon{width:18px;height:18px;margin-left:-4px}
.nur-btn:active:not(:disabled){transform:scale(.97)}
.nur-btn:disabled{opacity:.4;cursor:default}
.nur-btn--filled{background:var(--nur-primary);color:var(--nur-on-primary)}
.nur-btn--filled:hover:not(:disabled){filter:brightness(1.07);box-shadow:0 2px 8px -2px var(--nur-primary)}
.nur-btn--tonal{background:var(--nur-primary-soft)}
.nur-btn--tonal:hover:not(:disabled){filter:brightness(.97)}
.nur-btn--outlined{border-color:var(--nur-outline)}
.nur-btn--outlined:hover:not(:disabled),.nur-btn--text:hover:not(:disabled){background:var(--nur-primary-soft)}
.nur-btn--lg{min-height:46px;padding:0 22px;border-radius:14px;font-size:.9375rem}
.nur-btn--text{padding:0 12px}
.nur-btn--text .nur-icon{margin-left:0}

.nur-icon-btn{display:inline-grid;place-items:center;flex-shrink:0;width:40px;height:40px;padding:0;border:0;border-radius:999px;background:transparent;color:var(--nur-muted);cursor:pointer;transition:background-color .2s,color .2s,transform .08s}
.nur-icon-btn:hover:not(:disabled){background:var(--nur-surface-2);color:var(--nur-text)}
.nur-icon-btn:active:not(:disabled){transform:scale(.92)}
.nur-icon-btn--danger:hover:not(:disabled){background:var(--nur-error-soft);color:var(--nur-error)}
.nur-icon-btn:disabled{opacity:.35;cursor:default}

.nur-fab{position:fixed;right:max(24px,env(safe-area-inset-right));bottom:max(24px,env(safe-area-inset-bottom));z-index:20;display:inline-flex;align-items:center;justify-content:center;gap:10px;min-width:56px;height:56px;padding:0 16px;border:0;border-radius:18px;background:var(--nur-primary);color:var(--nur-on-primary);font:inherit;font-weight:650;cursor:pointer;box-shadow:0 8px 24px -8px rgb(0 0 0/.45);transition:transform .15s,box-shadow .2s}
.nur-fab:hover{transform:translateY(-2px);box-shadow:0 12px 28px -8px rgb(0 0 0/.5)}
.nur-fab .nur-icon{width:24px;height:24px}

.nur-field{display:flex;flex-direction:column;gap:6px;flex:1 1 auto;min-width:0}
.nur-field__label{font-size:.8125rem;font-weight:600;color:var(--nur-muted)}
.nur-field__box{display:flex;align-items:center;gap:10px;min-height:46px;padding:0 14px;border:1px solid var(--nur-outline);border-radius:14px;background:var(--nur-surface);transition:border-color .15s,box-shadow .15s}
.nur-field__box:focus-within{border-color:var(--nur-primary);box-shadow:0 0 0 4px var(--nur-primary-soft)}
.nur-field__box .nur-icon{color:var(--nur-muted)}
.nur-field__box:focus-within .nur-icon{color:var(--nur-primary)}
.nur-field__input{flex:1;min-width:0;height:44px;padding:0;border:0;outline:0;background:transparent;color:inherit;font:inherit}
.nur-field__box .nur-icon-btn{width:34px;height:34px;margin-right:-8px}
.nur-field__box .nur-icon-btn .nur-icon{color:inherit}
.nur-field__input[type=search]::-webkit-search-cancel-button{display:none}
.nur-field__input::placeholder{color:var(--nur-muted);opacity:1}
.nur-field.has-error .nur-field__box{border-color:var(--nur-error)}
.nur-field.has-error .nur-field__box:focus-within{box-shadow:0 0 0 4px var(--nur-error-soft)}
.nur-field__error{padding-left:4px;font-size:.8125rem;color:var(--nur-error);animation:nur-in .18s ease-out}
.nur-field--dense .nur-field__box{min-height:38px;border-radius:10px;padding:0 10px}
.nur-field--dense .nur-field__input{height:36px}
.nur-field__input--multi{height:auto;padding:11px 0;line-height:1.45;resize:vertical;align-self:stretch}

.nur-checkbox{appearance:none;-webkit-appearance:none;flex-shrink:0;width:22px;height:22px;margin:0;border:2px solid var(--nur-outline);border-radius:7px;background:transparent center/14px no-repeat;cursor:pointer;transition:background-color .15s,border-color .15s,transform .1s}
.nur-checkbox:hover{border-color:var(--nur-primary)}
.nur-checkbox:active{transform:scale(.88)}
.nur-checkbox:checked{border-color:var(--nur-primary);background-color:var(--nur-primary);background-image:url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'%3E%3Cpath d='M3.5 8.5l3 3 6-7' fill='none' stroke='white' stroke-width='2.4' stroke-linecap='round' stroke-linejoin='round'/%3E%3C/svg%3E")}
.nur-checkbox:disabled,.nur-switch:disabled{opacity:.4;cursor:default}

.nur-switch{appearance:none;-webkit-appearance:none;flex-shrink:0;width:46px;height:28px;margin:0;border-radius:999px;background:var(--nur-outline) radial-gradient(circle,#fff 9px,transparent 9.5px) no-repeat 0 50%/28px 28px;cursor:pointer;transition:background-color .2s,background-position .2s}
.nur-switch:checked{background-color:var(--nur-primary);background-position:18px 50%}

.nur-dropdown .nur-field__box{position:relative;padding:0}
.nur-dropdown .nur-icon{position:absolute;right:12px;pointer-events:none}
.nur-dropdown__select{flex:1;min-width:0;height:44px;padding:0 40px 0 14px;border:0;outline:0;border-radius:14px;background:transparent;color:inherit;font:inherit;appearance:none;-webkit-appearance:none;cursor:pointer}
.nur-dropdown__select option{background:var(--nur-surface);color:var(--nur-text)}
.nur-slider{display:flex;flex-direction:column;gap:8px;min-width:0}
.nur-slider__head{display:flex;align-items:baseline;justify-content:space-between;gap:12px}
.nur-slider__value{font-size:.875rem;font-weight:650;color:var(--nur-primary);font-variant-numeric:tabular-nums}
.nur-slider__input{--nur-fill:0%;appearance:none;-webkit-appearance:none;width:100%;height:28px;margin:0;background:transparent;cursor:pointer}
.nur-slider__input::-webkit-slider-runnable-track{height:6px;border-radius:999px;background:linear-gradient(to right,var(--nur-primary) var(--nur-fill),var(--nur-surface-2) var(--nur-fill))}
.nur-slider__input::-moz-range-track{height:6px;border-radius:999px;background:linear-gradient(to right,var(--nur-primary) var(--nur-fill),var(--nur-surface-2) var(--nur-fill))}
.nur-slider__input::-webkit-slider-thumb{-webkit-appearance:none;width:20px;height:20px;margin-top:-7px;border:0;border-radius:50%;background:var(--nur-primary);box-shadow:0 0 0 0 var(--nur-primary-soft);transition:box-shadow .15s}
.nur-slider__input::-moz-range-thumb{width:20px;height:20px;border:0;border-radius:50%;background:var(--nur-primary)}
.nur-slider__input:hover::-webkit-slider-thumb,.nur-slider__input:focus-visible::-webkit-slider-thumb{box-shadow:0 0 0 8px var(--nur-primary-soft)}
.nur-slider__input:focus-visible{outline:0}
.nur-field__input[type=date]{min-height:44px;color-scheme:inherit}
.nur-file{display:block;position:relative;cursor:pointer;border-radius:16px}
.nur-file > :not(input){pointer-events:none}
.nur-file__input{position:absolute;width:1px;height:1px;opacity:0;overflow:hidden}
.nur-file:focus-within{outline:2px solid var(--nur-primary);outline-offset:2px}
.nur-reorder__item{display:flex;align-items:center;background:var(--nur-surface);transition:box-shadow .15s,background-color .15s}
.nur-reorder__item + .nur-reorder__item,nur-r > .nur-reorder__item + .nur-reorder__item{border-top:1px solid var(--nur-outline)}
.nur-reorder__body{flex:1;min-width:0}
.nur-reorder__body .nur-tile{padding-left:4px}
.nur-reorder__handle{display:inline-flex;align-items:center;justify-content:center;flex-shrink:0;width:36px;height:44px;margin-left:8px;padding:0;border:0;border-radius:10px;background:transparent;color:var(--nur-muted);cursor:grab;touch-action:none}
.nur-reorder__handle:hover:not(:disabled){background:var(--nur-surface-2);color:var(--nur-text)}
.nur-reorder__handle:focus-visible{outline:2px solid var(--nur-primary);outline-offset:-2px}
.nur-reorder__handle:disabled{display:none}
.nur-reorder.is-reordering{cursor:grabbing;user-select:none;-webkit-user-select:none}
.nur-reorder.is-reordering .nur-reorder__handle{cursor:grabbing}
.nur-reorder__item.is-dragging{position:relative;z-index:1;border-radius:12px;background:var(--nur-surface-2);box-shadow:0 8px 24px -10px rgb(0 0 0/.45)}
.nur-chart{position:relative;margin:0;display:flex;flex-direction:column;gap:10px}
.nur-chart__plot{display:flex;align-items:stretch;gap:2px;margin:22px 0 26px;border-bottom:1px solid var(--nur-outline)}
.nur-chart__col{position:relative;flex:1;display:flex;flex-direction:column;align-items:center;justify-content:flex-end;min-width:0;outline:0;cursor:default;border-radius:8px 8px 0 0}
.nur-chart__bar{width:min(24px,70%);min-height:0;border-radius:4px 4px 0 0;background:var(--nur-primary);transition:height .3s cubic-bezier(.2,.8,.2,1),filter .15s}
.nur-chart__col:hover,.nur-chart__col:focus-visible{background:var(--nur-primary-soft)}
.nur-chart__col:hover .nur-chart__bar,.nur-chart__col:focus-visible .nur-chart__bar{filter:brightness(1.12)}
.nur-chart__col:focus-visible{box-shadow:inset 0 0 0 2px var(--nur-primary)}
.nur-chart__value{margin-bottom:4px;font-size:.75rem;font-weight:650;color:var(--nur-text);font-variant-numeric:tabular-nums;white-space:nowrap}
.nur-chart__label{position:absolute;top:calc(100% + 6px);font-size:.75rem;color:var(--nur-muted);white-space:nowrap}
.nur-chart__col.is-highlight .nur-chart__label{font-weight:700;color:var(--nur-text)}
.nur-chart__tip{position:absolute;top:4px;left:50%;z-index:2;display:none;flex-direction:column;align-items:center;gap:1px;padding:6px 10px;border-radius:10px;background:var(--nur-inverse);color:var(--nur-on-inverse);font-size:.75rem;white-space:nowrap;transform:translateX(-50%);pointer-events:none;box-shadow:0 6px 18px -6px rgb(0 0 0/.4)}
.nur-chart__tip strong{font-size:.875rem}
.nur-chart__col:first-child .nur-chart__tip{left:0;transform:none}
.nur-chart__col:last-child .nur-chart__tip{left:auto;right:0;transform:none}
.nur-chart__col:hover .nur-chart__value,.nur-chart__col:focus-visible .nur-chart__value{visibility:hidden}
.nur-chart__col:hover .nur-chart__tip,.nur-chart__col:focus-visible .nur-chart__tip{display:flex}
.nur-chart__switch{align-self:flex-end;padding:4px 10px;border:1px solid var(--nur-outline);border-radius:999px;background:transparent;color:var(--nur-muted);font:inherit;font-size:.75rem;font-weight:600;cursor:pointer}
.nur-chart__switch:hover{color:var(--nur-text);background:var(--nur-surface-2)}
.nur-chart__table{width:100%;border-collapse:collapse;font-size:.875rem}
.nur-chart__table caption{padding-bottom:8px;text-align:left;font-size:.8125rem;color:var(--nur-muted)}
.nur-chart__table th,.nur-chart__table td{padding:8px 4px;border-bottom:1px solid var(--nur-outline);text-align:left;font-weight:400}
.nur-chart__table td{text-align:right;font-variant-numeric:tabular-nums}
.nur-chart__table tr.is-highlight th,.nur-chart__table tr.is-highlight td{font-weight:700}
.nur-seg{display:inline-flex;gap:2px;padding:3px;border-radius:999px;background:var(--nur-surface-2)}
.nur-seg__item{flex:1;border:0;border-radius:999px;padding:7px 14px;background:transparent;color:var(--nur-muted);font:inherit;font-size:.8125rem;font-weight:650;white-space:nowrap;cursor:pointer;transition:background-color .2s,color .2s,box-shadow .2s}
.nur-seg__item:hover{color:var(--nur-text)}
.nur-seg__item.is-active{background:var(--nur-surface);color:var(--nur-text);box-shadow:0 1px 3px rgb(0 0 0/.16)}

.nur-root{min-height:100vh;min-height:100dvh;overflow-x:clip;background:var(--nur-bg);color:var(--nur-text)}
.nur-navigator,.nur-page{display:contents}
.nur-page:not([hidden]) > *{animation:nur-page .28s cubic-bezier(.2,.8,.2,1)}
.nur-navigator[data-dir=back] > nur-r > .nur-page:not([hidden]) > *{animation-name:nur-page-back}
.nur-page[hidden]{display:none!important}
body:has(.nur-dialog-layer){overflow:hidden}

.nur-scaffold{min-height:100vh;min-height:100dvh;display:flex;flex-direction:column;background:var(--nur-bg);color:var(--nur-text)}
.nur-scaffold__body{flex:1;display:flex;flex-direction:column;min-width:0;padding-bottom:env(safe-area-inset-bottom)}
.nur-appbar{position:sticky;top:0;z-index:10;display:flex;align-items:center;gap:12px;min-height:64px;padding:8px max(12px,env(safe-area-inset-right)) 8px max(16px,env(safe-area-inset-left));padding-top:max(8px,env(safe-area-inset-top));background:color-mix(in srgb,var(--nur-bg) 80%,transparent);-webkit-backdrop-filter:saturate(1.6) blur(16px);backdrop-filter:saturate(1.6) blur(16px);border-bottom:1px solid color-mix(in srgb,var(--nur-outline) 70%,transparent)}
.nur-appbar__leading{display:flex;align-items:center}
.nur-appbar__title{flex:1;min-width:0;font-size:1.25rem;font-weight:750;letter-spacing:-.015em}
.nur-appbar__title .nur-text{font:inherit;letter-spacing:inherit}
.nur-appbar__actions{display:flex;align-items:center;gap:4px}

.nur-card{background:var(--nur-surface);border:1px solid var(--nur-outline);border-radius:22px;box-shadow:0 1px 2px rgb(0 0 0/.04),0 16px 40px -24px rgb(0 0 0/.28);overflow:hidden}

.nur-list{display:flex;flex-direction:column}
.nur-tile{display:flex;align-items:center;gap:14px;min-height:60px;padding:8px 10px 8px 18px;transition:background-color .15s;animation:nur-in .22s ease-out}
.nur-tile + .nur-tile,nur-r > .nur-tile + .nur-tile{border-top:1px solid var(--nur-outline)}
.nur-tile:hover{background:color-mix(in srgb,var(--nur-surface-2) 55%,transparent)}
.nur-tile--tap{cursor:pointer}
.nur-tile__text{flex:1;min-width:0;display:flex;flex-direction:column;gap:2px}
.nur-tile__subtitle{font-size:.8125rem;color:var(--nur-muted)}
.nur-tile__trailing{display:flex;align-items:center;gap:2px;margin-left:auto}
.nur-divider{height:1px;margin:0;border:0;background:var(--nur-outline)}

.nur-chip{display:inline-flex;align-items:center;gap:6px;height:30px;padding:0 12px;border:1px solid var(--nur-outline);border-radius:999px;background:var(--nur-surface);color:var(--nur-text);font-size:.8125rem;font-weight:650;white-space:nowrap}
.nur-chip .nur-icon{width:16px;height:16px;margin-left:-2px}
.nur-chip--primary{border-color:transparent;background:var(--nur-primary-soft);color:var(--nur-primary)}
.nur-chip--success{border-color:transparent;background:var(--nur-success-soft);color:var(--nur-success)}
.nur-chip--danger{border-color:transparent;background:var(--nur-error-soft);color:var(--nur-error)}
.nur-chip--dense{height:22px;padding:0 8px;gap:4px;font-size:.75rem}
.nur-chip--dense .nur-icon{width:13px;height:13px}

.nur-progress{height:8px;overflow:hidden;border-radius:999px;background:var(--nur-surface-2)}
.nur-progress__bar{height:100%;border-radius:inherit;background:linear-gradient(90deg,var(--nur-primary),color-mix(in srgb,var(--nur-primary) 60%,var(--nur-success)));transition:width .45s cubic-bezier(.2,.8,.2,1)}

.nur-snackbar{position:fixed;left:50%;bottom:max(24px,calc(env(safe-area-inset-bottom) + 12px));z-index:30;display:flex;align-items:center;gap:12px;width:max-content;max-width:calc(100vw - 32px);min-height:52px;padding:6px 8px 6px 18px;border-radius:14px;background:var(--nur-inverse);color:var(--nur-on-inverse);font-size:.875rem;box-shadow:0 12px 32px -8px rgb(0 0 0/.45);transform:translateX(-50%);animation:nur-snack .28s cubic-bezier(.2,.8,.2,1)}
.nur-snackbar__text{flex:1;min-width:0}
.nur-snackbar .nur-btn{color:var(--nur-inverse-primary)}
.nur-snackbar .nur-btn:hover:not(:disabled){background:color-mix(in srgb,var(--nur-on-inverse) 10%,transparent)}

.nur-btn:focus-visible,.nur-icon-btn:focus-visible,.nur-fab:focus-visible,.nur-checkbox:focus-visible,.nur-switch:focus-visible,.nur-seg__item:focus-visible,.nur-tile--tap:focus-visible{outline:2px solid var(--nur-primary);outline-offset:2px}

.nur-dialog-layer{position:fixed;inset:0;z-index:40;display:grid;place-items:center;padding:max(16px,env(safe-area-inset-top)) max(16px,env(safe-area-inset-right)) max(16px,env(safe-area-inset-bottom)) max(16px,env(safe-area-inset-left));overflow-y:auto}
.nur-dialog-barrier{position:fixed;inset:0;background:rgb(10 10 20/.45);-webkit-backdrop-filter:blur(2px);backdrop-filter:blur(2px);animation:nur-fade .2s ease-out}
.nur-dialog{position:relative;width:100%;max-height:calc(100dvh - 32px);overflow:auto;background:var(--nur-surface);color:var(--nur-text);border:1px solid var(--nur-outline);border-radius:28px;box-shadow:0 24px 64px -16px rgb(0 0 0/.45);outline:none;animation:nur-pop .24s cubic-bezier(.2,.9,.25,1.05)}
.nur-focus-guard{position:fixed;width:1px;height:1px;overflow:hidden;opacity:0}
.nur-dialog-layer--bottom{place-items:end center;padding:0}
.nur-dialog-layer--start{place-items:stretch start;padding:0}
.nur-sheet{position:relative;width:100%;max-width:640px;max-height:85dvh;overflow:auto;padding:8px 8px max(16px,env(safe-area-inset-bottom));background:var(--nur-surface);color:var(--nur-text);border:1px solid var(--nur-outline);border-bottom:0;border-radius:28px 28px 0 0;box-shadow:0 -16px 48px -16px rgb(0 0 0/.4);outline:none;animation:nur-sheet .28s cubic-bezier(.2,.8,.2,1)}
.nur-sheet__handle{width:36px;height:4px;margin:4px auto 10px;border-radius:999px;background:var(--nur-outline)}
.nur-sheet .nur-tile,.nur-drawer .nur-tile{border-radius:16px;border-top:0!important;animation:none}
.nur-drawer{position:relative;display:flex;flex-direction:column;width:min(320px,85vw);height:100%;overflow:auto;padding:max(16px,env(safe-area-inset-top)) 12px max(16px,env(safe-area-inset-bottom));background:var(--nur-surface);color:var(--nur-text);border-right:1px solid var(--nur-outline);border-radius:0 28px 28px 0;box-shadow:16px 0 48px -16px rgb(0 0 0/.4);outline:none;animation:nur-drawer .28s cubic-bezier(.2,.8,.2,1)}
.nur-drawer__body{display:flex;flex-direction:column;gap:2px}
.nur-drawer__header{padding:12px 16px 20px;margin-bottom:8px;border-bottom:1px solid var(--nur-outline)}
.nur-tile--selected{background:var(--nur-primary-soft);color:var(--nur-primary)}
.nur-tile--selected:hover{background:var(--nur-primary-soft)}
.nur-tile--selected .nur-icon{color:var(--nur-primary)}

.nur-tabs{display:flex;gap:4px;overflow-x:auto;scrollbar-width:none;border-bottom:1px solid var(--nur-outline)}
.nur-tabs::-webkit-scrollbar{display:none}
.nur-tab{position:relative;display:inline-flex;align-items:center;justify-content:center;gap:8px;flex:1 0 auto;min-height:48px;padding:0 16px;border:0;background:transparent;color:var(--nur-muted);font:inherit;font-size:.875rem;font-weight:650;white-space:nowrap;cursor:pointer;transition:color .2s,background-color .2s;border-radius:12px 12px 0 0}
.nur-tab:hover{color:var(--nur-text);background:color-mix(in srgb,var(--nur-surface-2) 55%,transparent)}
.nur-tab.is-active{color:var(--nur-primary)}
.nur-tab__badge{min-width:22px;padding:1px 7px;border-radius:999px;background:var(--nur-surface-2);color:var(--nur-muted);font-size:.75rem;font-weight:700;line-height:1.5;text-align:center;font-variant-numeric:tabular-nums}
.nur-tab.is-active .nur-tab__badge{background:var(--nur-primary-soft);color:var(--nur-primary)}
.nur-tab::after{content:"";position:absolute;left:16px;right:16px;bottom:-1px;height:3px;border-radius:3px 3px 0 0;background:var(--nur-primary);transform:scaleX(0);transition:transform .25s cubic-bezier(.2,.8,.2,1)}
.nur-tab.is-active::after{transform:scaleX(1)}
.nur-tab:focus-visible{outline:2px solid var(--nur-primary);outline-offset:-2px}
.nur-tabs-view{display:flex;flex-direction:column;gap:16px}
.nur-tab-panel{animation:nur-fade .2s ease-out}
.nur-tab-panel[hidden]{display:none}

.nur-alert{display:flex;flex-direction:column;gap:12px;padding:24px}
.nur-alert__icon{display:grid;place-items:center;align-self:center;width:52px;height:52px;border-radius:999px;background:var(--nur-primary-soft);color:var(--nur-primary)}
.nur-alert__icon--danger{background:var(--nur-error-soft);color:var(--nur-error)}
.nur-alert__icon + .nur-alert__title{text-align:center}
.nur-alert__icon ~ .nur-alert__content{text-align:center}
.nur-alert__title{margin:0;font-size:1.25rem;font-weight:720;letter-spacing:-.01em;line-height:1.3}
.nur-alert__content{color:var(--nur-muted);font-size:.9375rem}
.nur-alert__actions{display:flex;flex-wrap:wrap;justify-content:flex-end;gap:8px;margin-top:8px}

@keyframes nur-page{from{opacity:0;transform:translateX(28px)}to{opacity:1;transform:none}}
@keyframes nur-page-back{from{opacity:0;transform:translateX(-28px)}to{opacity:1;transform:none}}
@keyframes nur-sheet{from{transform:translateY(100%)}to{transform:none}}
@keyframes nur-drawer{from{transform:translateX(-100%)}to{transform:none}}
@keyframes nur-fade{from{opacity:0}to{opacity:1}}
@keyframes nur-pop{from{opacity:0;transform:scale(.94) translateY(8px)}to{opacity:1;transform:none}}
@keyframes nur-in{from{opacity:0;transform:translateY(-4px)}to{opacity:1;transform:none}}
@keyframes nur-snack{from{opacity:0;transform:translate(-50%,16px)}to{opacity:1;transform:translate(-50%,0)}}
@media (prefers-reduced-motion:reduce){*,*::before,*::after{animation:none!important;transition:none!important}}
"#;
