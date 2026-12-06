//! Voqea ishlovchilari reestri. Platforma voqea kelganda [`dispatch`]ni chaqiradi.

use std::cell::RefCell;
use std::collections::HashMap;

/// Platformadan kelgan voqea ma'lumoti.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Event {
    /// `input`/`change` uchun maydon qiymati.
    pub value: String,
    /// Klaviatura voqealari uchun tugma nomi (`"Enter"`, `"Escape"`, ...).
    pub key: String,
    /// Checkbox holati.
    pub checked: bool,
    /// Bosish ichkaridagi boshqa interaktiv element (tugma, maydon, checkbox...)
    /// ustida bo'ldi — u "o'ziniki" qilib oldi. Flutter'dagi gesture arena kabi:
    /// eng ichki boshqaruv elementi g'olib. `on_click` bunday voqealarni o'tkazib yuboradi.
    pub claimed: bool,
}

type Handler = Box<dyn FnMut(&Event)>;

enum Slot {
    Ready(Handler),
    Running,
}

struct Registry {
    next: u32,
    slots: HashMap<u32, Slot>,
}

thread_local! {
    static REG: RefCell<Registry> = RefCell::new(Registry { next: 1, slots: HashMap::new() });
}

/// Ishlovchini ro'yxatga oladi. ID'lar qayta ishlatilmaydi — eski tugundan kelgan
/// kechikkan voqea boshqa ishlovchiga tushib qolmaydi.
pub fn register(handler: impl FnMut(&Event) + 'static) -> u32 {
    REG.with(|r| {
        let mut r = r.borrow_mut();
        let id = r.next;
        r.next = r.next.checked_add(1).expect("nur: voqea ID'lari tugadi");
        r.slots.insert(id, Slot::Ready(Box::new(handler)));
        id
    })
}

pub fn free(id: u32) {
    let removed = REG.with(|r| r.borrow_mut().slots.remove(&id));
    drop(removed);
}

/// Voqeani ishlovchiga yetkazadi. Ishlovchi ichidagi barcha o'zgarishlar
/// bitta yangilanishga birlashtiriladi.
pub fn dispatch(id: u32, event: &Event) {
    let handler = REG.with(|r| {
        let mut r = r.borrow_mut();
        let slot = r.slots.get_mut(&id)?;
        match std::mem::replace(slot, Slot::Running) {
            Slot::Ready(h) => Some(h),
            Slot::Running => None, // o'z-o'zini qayta chaqirish — e'tiborsiz
        }
    });
    let Some(mut handler) = handler else { return };

    crate::reactive::batch(|| handler(event));

    // Ishlash davomida o'chirilgan bo'lsa — qaytarib qo'ymaymiz.
    let leftover = REG.with(|r| {
        let mut r = r.borrow_mut();
        match r.slots.get_mut(&id) {
            Some(slot @ Slot::Running) => {
                *slot = Slot::Ready(handler);
                None
            }
            _ => Some(handler),
        }
    });
    drop(leftover);
}

/// Tirik ishlovchilar soni (testlar uchun).
#[doc(hidden)]
pub fn live() -> usize {
    REG.with(|r| r.borrow().slots.len())
}

/// `ms` millisekunddan keyin `f`ni bir marta bajaradi.
pub fn timeout(ms: u32, f: impl FnOnce() + 'static) {
    use std::cell::Cell;
    use std::rc::Rc;
    let id = Rc::new(Cell::new(0));
    let own_id = id.clone();
    let mut f = Some(f);
    let registered = register(move |_| {
        if let Some(f) = f.take() {
            f();
        }
        free(own_id.get());
    });
    id.set(registered);
    crate::backend::current().set_timeout(ms, registered);
}
