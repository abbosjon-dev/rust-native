//! `user-select: none`: sahifa matnini belgilashdan chiqariladi.

use nur::el;
use nur_native::{Headless, Options};

#[test]
fn user_select_none_is_skipped() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(320, 160), || {
        el("div")
            .child(el("p").child("Birinchi qator"))
            .child(
                el("p")
                    .style("user-select", "none")
                    .child(el("span").child("Belgilanmaydi")),
            )
            .child(el("p").child("Uchinchi qator"))
    }) else {
        return;
    };
    h.settle();
    h.backend.key("a", None, false, true);
    let sel = h.backend.doc_selection().expect("belgilash");
    assert!(sel.contains("Birinchi qator"), "{sel}");
    assert!(sel.contains("Uchinchi qator"), "{sel}");
    assert!(!sel.contains("Belgilanmaydi"), "{sel}");
}
