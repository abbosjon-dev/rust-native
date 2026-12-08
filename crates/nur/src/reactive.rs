//! # Reaktivlik yadrosi
//!
//! Nur "nozik donador" (fine-grained) reaktivlikdan foydalanadi: Virtual DOM yo'q.
//! Har bir dinamik qism (matn, atribut, ro'yxat) o'zi o'qigan signallarga obuna
//! bo'ladi va faqat o'sha signal o'zgarganda — faqat o'sha joy yangilanadi.
//!
//! Asosiy tushunchalar:
//! - [`Signal`] — o'zgaruvchan qiymat. O'qilganda kuzatiladi, yozilganda obunachilarni uyg'otadi.
//! - [`effect`] — signal o'zgarganda qayta ishlaydigan funksiya.
//! - [`Owner`] — egalik daraxti. Owner yo'q qilinganda (dispose) uning signallari,
//!   effektlari, voqea ishlovchilari va DOM tugunlari ham tozalanadi — xotira oqmaydi.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::marker::PhantomData;
use std::rc::Rc;

/// Bir bosqichda ishlashi mumkin bo'lgan effektlar chegarasi (cheksiz sikldan himoya).
const MAX_EFFECT_RUNS: usize = 100_000;

/// Egalik daraxtidagi tugun identifikatori.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Owner {
    idx: u32,
    generation: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct SignalKey {
    idx: u32,
    generation: u32,
}

type Value = Rc<RefCell<dyn Any>>;
type EffectFn = Rc<RefCell<dyn FnMut()>>;

struct SignalData {
    value: Value,
    subscribers: Vec<Owner>,
}

#[derive(Default)]
struct OwnerData {
    parent: Option<Owner>,
    children: Vec<Owner>,
    effect: Option<EffectFn>,
    /// Effekt oxirgi marta o'qigan signallar.
    sources: Vec<SignalKey>,
    /// Shu owner ichida yaratilgan signallar.
    signals: Vec<SignalKey>,
    cleanups: Vec<Box<dyn FnOnce()>>,
    contexts: Vec<Rc<dyn Any>>,
}

/// Avlod (generation) hisoblagichli arena: eski ID qayta ishlatilgan slotga tegib ketmaydi.
struct Arena<T> {
    slots: Vec<(u32, Option<T>)>,
    free: Vec<u32>,
}

impl<T> Arena<T> {
    const fn new() -> Self {
        Self {
            slots: Vec::new(),
            free: Vec::new(),
        }
    }

    fn insert(&mut self, value: T) -> (u32, u32) {
        if let Some(idx) = self.free.pop() {
            let slot = &mut self.slots[idx as usize];
            slot.1 = Some(value);
            (idx, slot.0)
        } else {
            self.slots.push((0, Some(value)));
            ((self.slots.len() - 1) as u32, 0)
        }
    }

    fn get(&self, idx: u32, generation: u32) -> Option<&T> {
        match self.slots.get(idx as usize) {
            Some((g, data)) if *g == generation => data.as_ref(),
            _ => None,
        }
    }

    fn get_mut(&mut self, idx: u32, generation: u32) -> Option<&mut T> {
        match self.slots.get_mut(idx as usize) {
            Some((g, data)) if *g == generation => data.as_mut(),
            _ => None,
        }
    }

    fn remove(&mut self, idx: u32, generation: u32) -> Option<T> {
        let slot = self.slots.get_mut(idx as usize)?;
        if slot.0 != generation {
            return None;
        }
        let data = slot.1.take()?;
        slot.0 = slot.0.wrapping_add(1);
        self.free.push(idx);
        Some(data)
    }

    fn live(&self) -> usize {
        self.slots.iter().filter(|s| s.1.is_some()).count()
    }
}

struct Runtime {
    signals: Arena<SignalData>,
    owners: Arena<OwnerData>,
    /// Hozir yaratilayotgan narsalar egasi.
    owner: Option<Owner>,
    /// Hozir o'qishlarni kuzatayotgan effekt.
    observer: Option<Owner>,
    /// Ilova ildizi: voqea ishlovchilari ichida (owner yo'q joyda) context shu yerdan qidiriladi.
    root: Option<Owner>,
    pending: VecDeque<Owner>,
    batch: u32,
    flushing: bool,
}

impl Runtime {
    const fn new() -> Self {
        Self {
            signals: Arena::new(),
            owners: Arena::new(),
            owner: None,
            observer: None,
            root: None,
            pending: VecDeque::new(),
            batch: 0,
            flushing: false,
        }
    }

    fn owner_mut(&mut self, o: Owner) -> Option<&mut OwnerData> {
        self.owners.get_mut(o.idx, o.generation)
    }

    fn new_owner(&mut self, parent: Option<Owner>, effect: Option<EffectFn>) -> Owner {
        let (idx, generation) = self.owners.insert(OwnerData {
            parent,
            effect,
            ..OwnerData::default()
        });
        let owner = Owner { idx, generation };
        if let Some(p) = parent.and_then(|p| self.owner_mut(p)) {
            p.children.push(owner);
        }
        owner
    }

    fn unsubscribe(&mut self, o: Owner, sources: &[SignalKey]) {
        for s in sources {
            if let Some(sig) = self.signals.get_mut(s.idx, s.generation) {
                sig.subscribers.retain(|x| *x != o);
            }
        }
    }
}

thread_local! {
    static RT: RefCell<Runtime> = const { RefCell::new(Runtime::new()) };
}

/// Runtime'ga qisqa muddatli kirish. Ichida hech qachon foydalanuvchi kodi chaqirilmaydi.
fn rt<R>(f: impl FnOnce(&mut Runtime) -> R) -> R {
    RT.with(|r| f(&mut r.borrow_mut()))
}

// ───────────────────────────── Signal ─────────────────────────────

/// Reaktiv qiymat. `Copy` — closure'larga bemalol ko'chiriladi.
///
/// ```ignore
/// let count = signal(0);
/// count.update(|n| *n += 1);
/// assert_eq!(count.get(), 1);
/// ```
pub struct Signal<T> {
    key: SignalKey,
    _t: PhantomData<fn() -> T>,
}

impl<T> Clone for Signal<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Signal<T> {}

impl<T> PartialEq for Signal<T> {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl<T> std::fmt::Debug for Signal<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Signal#{}", self.key.idx)
    }
}

/// Joriy owner ichida yangi signal yaratadi.
pub fn signal<T: 'static>(value: T) -> Signal<T> {
    signal_in(current_owner(), value)
}

fn signal_in<T: 'static>(owner: Option<Owner>, value: T) -> Signal<T> {
    rt(|r| {
        let value: Value = Rc::new(RefCell::new(value));
        let (idx, generation) = r.signals.insert(SignalData {
            value,
            subscribers: Vec::new(),
        });
        let key = SignalKey { idx, generation };
        if let Some(o) = owner.and_then(|o| r.owner_mut(o)) {
            o.signals.push(key);
        }
        Signal {
            key,
            _t: PhantomData,
        }
    })
}

impl<T: 'static> Signal<T> {
    fn value(&self, track: bool) -> Value {
        rt(|r| {
            let Runtime {
                signals,
                owners,
                observer,
                ..
            } = r;
            let Some(data) = signals.get_mut(self.key.idx, self.key.generation) else {
                panic!("nur: o'chirilgan (dispose qilingan) signal ishlatildi: {self:?}");
            };
            if track {
                if let Some(o) = *observer {
                    if !data.subscribers.contains(&o) {
                        data.subscribers.push(o);
                        if let Some(od) = owners.get_mut(o.idx, o.generation) {
                            od.sources.push(self.key);
                        }
                    }
                }
            }
            data.value.clone()
        })
    }

    /// Qiymatga havola orqali kiradi va o'qishni kuzatadi.
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        let v = self.value(true);
        let b = v.borrow();
        f(b.downcast_ref::<T>().expect("nur: signal turi mos emas"))
    }

    /// Kuzatmasdan o'qiydi (effekt obuna bo'lmaydi).
    pub fn with_untracked<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        let v = self.value(false);
        let b = v.borrow();
        f(b.downcast_ref::<T>().expect("nur: signal turi mos emas"))
    }

    /// Qiymatni o'zgartiradi va obunachilarni uyg'otadi. Closure natijasini qaytaradi.
    pub fn update<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        let v = self.value(false);
        let result = {
            let mut b = v.borrow_mut();
            f(b.downcast_mut::<T>().expect("nur: signal turi mos emas"))
        };
        self.notify();
        result
    }

    /// Yangi qiymat o'rnatadi.
    pub fn set(&self, value: T) {
        self.update(|v| *v = value);
    }

    /// Faqat qiymat haqiqatan o'zgargan bo'lsa yozadi.
    pub fn set_if_changed(&self, value: T)
    where
        T: PartialEq,
    {
        if self.with_untracked(|cur| *cur != value) {
            self.set(value);
        }
    }

    fn notify(&self) {
        rt(|r| {
            let Runtime {
                signals, pending, ..
            } = r;
            if let Some(data) = signals.get(self.key.idx, self.key.generation) {
                for s in &data.subscribers {
                    if !pending.contains(s) {
                        pending.push_back(*s);
                    }
                }
            }
        });
        flush();
    }
}

impl<T: Clone + 'static> Signal<T> {
    /// Qiymat nusxasini qaytaradi va o'qishni kuzatadi.
    pub fn get(&self) -> T {
        self.with(T::clone)
    }

    pub fn get_untracked(&self) -> T {
        self.with_untracked(T::clone)
    }
}

// ───────────────────────────── Memo ─────────────────────────────

/// Hisoblangan (derived) qiymat: manbalari o'zgarganda qayta hisoblanadi va
/// natija rostdan o'zgargandagina obunachilarni uyg'otadi.
pub struct Memo<T>(Signal<T>);

impl<T> Clone for Memo<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Memo<T> {}

impl<T: 'static> Memo<T> {
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        self.0.with(f)
    }
}

impl<T: Clone + 'static> Memo<T> {
    pub fn get(&self) -> T {
        self.0.get()
    }
}

pub fn memo<T: Clone + PartialEq + 'static>(f: impl Fn() -> T + 'static) -> Memo<T> {
    let owner = current_owner();
    let slot: Rc<Cell<Option<Signal<T>>>> = Rc::new(Cell::new(None));
    let inner = slot.clone();
    effect(move || {
        let value = f();
        match inner.get() {
            Some(s) => s.set_if_changed(value),
            None => inner.set(Some(signal_in(owner, value))),
        }
    });
    Memo(slot.get().expect("memo effekti darhol ishlaydi"))
}

// ───────────────────────────── Effektlar ─────────────────────────────

/// Reaktiv effekt yaratadi: darhol bir marta ishlaydi, keyin u o'qigan
/// signallardan biri o'zgarganda qayta ishlaydi.
pub fn effect(f: impl FnMut() + 'static) -> Owner {
    let f: EffectFn = Rc::new(RefCell::new(f));
    let owner = rt(|r| {
        let parent = r.owner;
        r.new_owner(parent, Some(f))
    });
    run_effect(owner);
    owner
}

fn run_effect(o: Owner) {
    let prepared = rt(|r| {
        let data = r.owner_mut(o)?;
        let effect = data.effect.clone()?;
        let sources = std::mem::take(&mut data.sources);
        let children = std::mem::take(&mut data.children);
        let cleanups = std::mem::take(&mut data.cleanups);
        r.unsubscribe(o, &sources);
        Some((effect, children, cleanups))
    });
    let Some((effect, children, cleanups)) = prepared else {
        return;
    };

    // Oldingi ishga tushirishdan qolgan narsalarni tozalaymiz.
    for child in children {
        dispose(child);
    }
    for cleanup in cleanups.into_iter().rev() {
        cleanup();
    }

    let prev = rt(|r| {
        let prev = (r.owner, r.observer);
        r.owner = Some(o);
        r.observer = Some(o);
        r.batch += 1;
        prev
    });
    if let Ok(mut f) = effect.try_borrow_mut() {
        f();
    }
    rt(|r| {
        r.owner = prev.0;
        r.observer = prev.1;
        r.batch -= 1;
    });
    flush();
}

fn flush() {
    let busy = rt(|r| {
        if r.flushing || r.batch > 0 {
            true
        } else {
            r.flushing = true;
            false
        }
    });
    if busy {
        return;
    }
    let mut runs = 0;
    while let Some(o) = rt(|r| r.pending.pop_front()) {
        runs += 1;
        if runs > MAX_EFFECT_RUNS {
            rt(|r| {
                r.pending.clear();
                r.flushing = false;
            });
            panic!("nur: effektlar cheksiz siklga tushdi (signal o'zini o'zi yangilayapti)");
        }
        run_effect(o);
    }
    rt(|r| r.flushing = false);
}

/// Bir nechta o'zgarishni bitta yangilanishga birlashtiradi.
pub fn batch<R>(f: impl FnOnce() -> R) -> R {
    rt(|r| r.batch += 1);
    let result = f();
    rt(|r| r.batch -= 1);
    flush();
    result
}

/// Ichidagi o'qishlar kuzatilmaydi.
pub fn untrack<R>(f: impl FnOnce() -> R) -> R {
    let prev = rt(|r| r.observer.take());
    let result = f();
    rt(|r| r.observer = prev);
    result
}

// ───────────────────────────── Egalik ─────────────────────────────

pub fn current_owner() -> Option<Owner> {
    rt(|r| r.owner)
}

/// Joriy owner ostida yangi owner ochadi va `f`ni uning ichida bajaradi.
pub fn scope<R>(f: impl FnOnce() -> R) -> (Owner, R) {
    scope_in(current_owner(), f)
}

/// [`scope_in`] kabi, lekin ichidagi o'qishlar joriy kuzatuvchiga (effektga)
/// yoziladi: [`crate::flow::dynamic`] shu orqali qayta qurilishni biladi.
pub(crate) fn scope_tracked<R>(parent: Option<Owner>, f: &dyn Fn() -> R) -> (Owner, R) {
    let (owner, prev) = rt(|r| {
        let owner = r.new_owner(parent, None);
        let prev = r.owner.replace(owner);
        (owner, prev)
    });
    let result = f();
    rt(|r| r.owner = prev);
    (owner, result)
}

/// Berilgan ota ostida yangi owner ochadi. Ichidagi o'qishlar kuzatilmaydi.
pub fn scope_in<R>(parent: Option<Owner>, f: impl FnOnce() -> R) -> (Owner, R) {
    let (owner, prev) = rt(|r| {
        let owner = r.new_owner(parent, None);
        let prev = (r.owner, r.observer);
        r.owner = Some(owner);
        r.observer = None;
        (owner, prev)
    });
    let result = f();
    rt(|r| {
        r.owner = prev.0;
        r.observer = prev.1;
    });
    (owner, result)
}

/// Joriy owner yo'q qilinganda (yoki effekt qayta ishlaganda) chaqiriladi.
pub fn on_cleanup(f: impl FnOnce() + 'static) {
    rt(|r| {
        if let Some(o) = r.owner.and_then(|o| r.owner_mut(o)) {
            o.cleanups.push(Box::new(f));
        }
    });
}

/// Joriy owner va uning barcha avlodlariga qiymat beradi (Flutter'dagi InheritedWidget).
pub fn provide_context<T: 'static>(value: T) {
    rt(|r| {
        if let Some(o) = r.owner.and_then(|o| r.owner_mut(o)) {
            o.contexts.push(Rc::new(value));
        }
    });
}

/// Eng yaqin ota-onadan [`provide_context`] bilan berilgan qiymatni topadi.
/// Owner yo'q joyda (masalan, tugma bosilganda) ilova ildizidan qidiradi.
pub fn use_context<T: Clone + 'static>() -> Option<T> {
    let found = rt(|r| {
        let mut cur = r.owner.or(r.root);
        while let Some(o) = cur {
            let data = r.owners.get(o.idx, o.generation)?;
            if let Some(v) = data.contexts.iter().rev().find(|c| (***c).is::<T>()) {
                return Some(v.clone());
            }
            cur = data.parent;
        }
        None
    })?;
    // Foydalanuvchi `clone()` kodi runtime qulfidan tashqarida chaqiriladi.
    (*found).downcast_ref::<T>().cloned()
}

/// Ilova ildizini belgilaydi (`nur::mount` chaqiradi).
#[doc(hidden)]
pub fn set_root(owner: Option<Owner>) {
    rt(|r| r.root = owner);
}

/// Owner va uning butun pastki daraxtini yo'q qiladi.
pub fn dispose(o: Owner) {
    let removed = rt(|r| {
        let data = r.owners.remove(o.idx, o.generation)?;
        if let Some(p) = data.parent.and_then(|p| r.owner_mut(p)) {
            p.children.retain(|c| *c != o);
        }
        r.unsubscribe(o, &data.sources);
        let values: Vec<SignalData> = data
            .signals
            .iter()
            .filter_map(|s| r.signals.remove(s.idx, s.generation))
            .collect();
        Some((data, values))
    });
    let Some((data, values)) = removed else {
        return;
    };
    for child in data.children {
        dispose(child);
    }
    for cleanup in data.cleanups.into_iter().rev() {
        cleanup();
    }
    // Qiymatlar runtime qulfidan tashqarida tushiriladi (Drop xavfsiz).
    drop(values);
}

/// Tirik signal va ownerlar soni — xotira oqishini testlash uchun.
#[doc(hidden)]
pub fn stats() -> (usize, usize) {
    rt(|r| (r.signals.live(), r.owners.live()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_reruns_only_on_change() {
        let (_root, ()) = scope_in(None, || {
            let a = signal(1);
            let runs = Rc::new(Cell::new(0));
            let seen = Rc::new(Cell::new(0));
            let (r2, s2) = (runs.clone(), seen.clone());
            effect(move || {
                r2.set(r2.get() + 1);
                s2.set(a.get());
            });
            assert_eq!((runs.get(), seen.get()), (1, 1));
            a.set(5);
            assert_eq!((runs.get(), seen.get()), (2, 5));
            a.set_if_changed(5);
            assert_eq!(runs.get(), 2);
        });
    }

    #[test]
    fn batch_coalesces_updates() {
        scope_in(None, || {
            let a = signal(0);
            let b = signal(0);
            let runs = Rc::new(Cell::new(0));
            let r2 = runs.clone();
            effect(move || {
                a.get();
                b.get();
                r2.set(r2.get() + 1);
            });
            batch(|| {
                a.set(1);
                b.set(2);
            });
            assert_eq!(runs.get(), 2);
        });
    }

    #[test]
    fn dynamic_dependencies_are_tracked() {
        scope_in(None, || {
            let flag = signal(true);
            let a = signal(1);
            let b = signal(10);
            let out = Rc::new(Cell::new(0));
            let o2 = out.clone();
            effect(move || o2.set(if flag.get() { a.get() } else { b.get() }));
            assert_eq!(out.get(), 1);
            flag.set(false);
            assert_eq!(out.get(), 10);
            a.set(2); // endi a kuzatilmaydi
            assert_eq!(out.get(), 10);
            b.set(20);
            assert_eq!(out.get(), 20);
        });
    }

    #[test]
    fn memo_only_notifies_on_real_change() {
        scope_in(None, || {
            let n = signal(2);
            let even = memo(move || n.get() % 2 == 0);
            let runs = Rc::new(Cell::new(0));
            let r2 = runs.clone();
            effect(move || {
                even.get();
                r2.set(r2.get() + 1);
            });
            n.set(4);
            assert_eq!(runs.get(), 1);
            n.set(5);
            assert_eq!(runs.get(), 2);
        });
    }

    #[test]
    fn effect_can_update_other_signal() {
        scope_in(None, || {
            let a = signal(1);
            let double = signal(0);
            effect(move || double.set(a.get() * 2));
            assert_eq!(double.get_untracked(), 2);
            a.set(7);
            assert_eq!(double.get_untracked(), 14);
        });
    }

    #[test]
    fn dispose_frees_everything_and_runs_cleanups() {
        let before = stats();
        let cleaned = Rc::new(Cell::new(false));
        let c2 = cleaned.clone();
        let (root, sig) = scope_in(None, move || {
            let s = signal(0);
            effect(move || {
                s.get();
            });
            on_cleanup(move || c2.set(true));
            s
        });
        dispose(root);
        assert!(cleaned.get());
        assert_eq!(stats(), before);
        let _ = sig; // signal endi yaroqsiz
    }

    #[test]
    fn context_is_inherited_by_descendants() {
        scope_in(None, || {
            provide_context(42u32);
            let (_, inner) = scope(|| {
                provide_context("ichki");
                scope(|| (use_context::<u32>(), use_context::<&str>())).1
            });
            assert_eq!(inner, (Some(42), Some("ichki")));
            assert_eq!(
                use_context::<&str>(),
                None,
                "ichki qiymat tashqariga chiqmaydi"
            );
        });
    }

    #[test]
    #[should_panic(expected = "cheksiz sikl")]
    fn infinite_loop_is_detected() {
        scope_in(None, || {
            let a = signal(0);
            effect(move || {
                let v = a.get();
                a.set(v + 1);
            });
        });
    }
}
