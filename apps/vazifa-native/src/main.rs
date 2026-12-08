//! Vazifa — native oynada. Ilova kodi web versiya bilan bir xil (`vazifa::app`).
//!
//! ```text
//! cargo run -p vazifa-native                 # oyna (X11)
//! cargo run -p vazifa-native -- --png a.png  # oynasiz: bitta kadrni rasmga
//! ```

use nur_native::{Headless, Options};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let opts = Options::new("Vazifa");
    if let Some(i) = args.iter().position(|a| a == "--png") {
        let path = args.get(i + 1).map_or("vazifa.png", String::as_str);
        let Some(h) = Headless::new(&opts.ephemeral(), vazifa::app) else {
            eprintln!("shrift topilmadi");
            std::process::exit(1);
        };
        h.settle();
        if let Err(e) = h.save_png(path) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    if let Err(e) = nur_native::run(opts, vazifa::app) {
        eprintln!("vazifa-native: {e}");
        std::process::exit(1);
    }
}
