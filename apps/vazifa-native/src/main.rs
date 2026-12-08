//! Vazifa — native oynada. Ilova kodi web versiya bilan bir xil (`vazifa::app`).
//!
//! ```text
//! cargo run -p vazifa-native                 # oyna (X11)
//! cargo run -p vazifa-native -- --png a.png  # oynasiz: bitta kadrni rasmga
//! ```

use nur_native::{Headless, Options};

/// Web versiyadagi favicon bilan bir xil.
const ICON: &str = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 32 32'><rect width='32' height='32' rx='8' fill='#5b5bd6'/><path d='M9 16.5l4.5 4.5L23 11' fill='none' stroke='white' stroke-width='3.2' stroke-linecap='round' stroke-linejoin='round'/></svg>";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let opts = Options::new("Vazifa").icon(ICON);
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
