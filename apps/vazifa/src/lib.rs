//! # Vazifa — Nur UI'da yozilgan namunaviy ilova
//!
//! - [`model`] — sof mantiq (UI'siz, to'liq test qilingan)
//! - [`app`] — ko'rinish

mod app;
pub mod model;

pub use app::app;

nur::start!(app);
