//! # Boshqaruv oqimi: shartli va ro'yxatli ko'rinishlar
//!
//! Har bir tarmoq/element o'z owner'ida quriladi, shuning uchun u ekrandan
//! olinganda uning signallari, effektlari, voqealari va tugunlari to'liq tozalanadi.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use crate::backend::{self, LogLevel, NodeId};
use crate::reactive::{Owner, current_owner, dispose, effect, scope_in, scope_tracked, untrack};
use crate::view::{View, Widget, create_node};

/// Shart bo'yicha ikki ko'rinishdan birini ko'rsatadi.
/// Shart qiymati o'zgargandagina tarmoq qayta quriladi.
pub fn show<A, B>(
    cond: impl Fn() -> bool + 'static,
    then: impl Fn() -> A + 'static,
    otherwise: impl Fn() -> B + 'static,
) -> View
where
    A: Widget,
    B: Widget,
{
    let region = create_node("nur-r");
    let parent = current_owner();
    let mut current: Option<(bool, Owner, NodeId)> = None;

    effect(move || {
        let c = cond();
        if matches!(current, Some((prev, ..)) if prev == c) {
            return;
        }
        untrack(|| {
            let b = backend::current();
            if let Some((_, owner, node)) = current.take() {
                b.remove(node);
                dispose(owner);
            }
            let (owner, view) = scope_in(parent, || {
                if c {
                    then().into_view()
                } else {
                    otherwise().into_view()
                }
            });
            b.append_child(region, view.node());
            current = Some((c, owner, view.node()));
        });
    });
    View::from_node(region)
}

/// Bog'liq signallardan biri o'zgarganda butun ko'rinishni qaytadan quradi.
///
/// Kichik, tez-tez o'zgarmaydigan bloklar uchun eng sodda (va wasm'da eng
/// arzon) yo'l: kalit ham, solishtirish ham yo'q. Katta ro'yxatlar uchun — [`each`].
pub fn dynamic(render: impl Fn() -> View + 'static) -> View {
    rebuild(Box::new(render))
}

fn rebuild(render: Box<dyn Fn() -> View>) -> View {
    let region = create_node("nur-r");
    let parent = current_owner();
    let mut current: Option<Slot> = None;
    effect(move || {
        // Bog'liqliklar shu effektga yozilsin, ichki effektlar esa yangi owner'da.
        let (owner, view) = scope_tracked(parent, &render);
        untrack(|| {
            let b = backend::current();
            if let Some(old) = current.take() {
                b.remove(old.node);
                dispose(old.owner);
            }
            b.append_child(region, view.node());
        });
        current = Some(Slot {
            owner,
            node: view.node(),
        });
    });
    View::from_node(region)
}

/// Shart rost bo'lganda ko'rsatadi, aks holda hech narsa.
pub fn when<A: Widget>(cond: impl Fn() -> bool + 'static, then: impl Fn() -> A + 'static) -> View {
    show(cond, then, || ())
}

/// Ro'yxatdagi bitta chizilgan element: uning owner'i va ildiz tuguni.
#[derive(Clone, Copy)]
struct Slot {
    owner: Owner,
    node: NodeId,
}

/// Kalitli ro'yxat. Faqat o'zgargan elementlar qayta quriladi, qolganlari
/// joyida qoladi yoki minimal DOM amallari bilan ko'chiriladi.
///
/// - `items` — reaktiv ro'yxat manbai
/// - `key` — har bir element uchun noyob kalit
/// - `render` — bitta elementni chizadi (element qiymati o'zgarsa qayta chaqiriladi)
///
/// Kod hajmi: generic qism faqat kalitlarni solishtirib "reja" tuzadi
/// (har bir yangi element uchun — qayta ishlatiladigan eski indeks yoki yangi qurish).
/// DOM amallari esa bitta umumiy [`reconcile`] funksiyasida — u har bir element
/// turi uchun wasm'da qayta nusxalanmaydi.
pub fn each<T, K, V>(
    items: impl Fn() -> Vec<T> + 'static,
    key: impl Fn(&T) -> K + 'static,
    render: impl Fn(T) -> V + 'static,
) -> View
where
    T: Clone + PartialEq + 'static,
    K: Eq + Hash + 'static,
    V: Widget,
{
    let region = create_node("nur-r");
    let parent = current_owner();
    // Joriy holat: parallel ro'yxatlar.
    let mut keys: Vec<K> = Vec::new();
    let mut values: Vec<T> = Vec::new();
    let mut slots: Vec<Slot> = Vec::new();

    effect(move || {
        let next_items = items();
        untrack(|| {
            // Bitta xarita turi (`K → indeks`) eski va yangi kalitlar uchun.
            let old_index: HashMap<&K, usize> =
                keys.iter().enumerate().map(|(i, k)| (k, i)).collect();
            let next_keys: Vec<K>;
            let mut next_values: Vec<T> = Vec::with_capacity(next_items.len());
            let mut plan: Vec<Option<usize>> = Vec::with_capacity(next_items.len());
            {
                let mut seen: HashMap<&K, usize> = HashMap::with_capacity(next_items.len());
                let mut fresh: Vec<K> = Vec::with_capacity(next_items.len());
                for item in next_items {
                    fresh.push(key(&item));
                    next_values.push(item);
                }
                let mut keep = vec![true; fresh.len()];
                for (i, k) in fresh.iter().enumerate() {
                    if seen.insert(k, i).is_some() {
                        keep[i] = false;
                        continue;
                    }
                    let reuse = old_index
                        .get(k)
                        .copied()
                        .filter(|&old| values[old] == next_values[i]);
                    plan.push(reuse);
                }
                drop(seen);
                if keep.iter().any(|k| !k) {
                    backend::current().log(
                        LogLevel::Warn,
                        "nur::each: takroriy kalit, element o'tkazib yuborildi",
                    );
                    let mut flags = keep.iter();
                    next_values.retain(|_| *flags.next().unwrap_or(&true));
                    let mut flags = keep.iter();
                    fresh.retain(|_| *flags.next().unwrap_or(&true));
                }
                next_keys = fresh;
            }
            drop(old_index);

            let old_slots = std::mem::take(&mut slots);
            slots = reconcile(region, old_slots, &plan, &mut |i| {
                let item = next_values[i].clone();
                let (owner, view) = scope_in(parent, || render(item).into_view());
                Slot {
                    owner,
                    node: view.node(),
                }
            });
            keys = next_keys;
            values = next_values;
        });
    });
    View::from_node(region)
}

/// `each`ning generic bo'lmagan qismi: eskilarni tozalaydi, yangilarini quradi va
/// DOM tartibini rejaga moslaydi. `plan[i]` — `i`-o'ringa qayta ishlatiladigan eski
/// element indeksi yoki `None` (yangi qurish).
fn reconcile(
    region: NodeId,
    old: Vec<Slot>,
    plan: &[Option<usize>],
    build: &mut dyn FnMut(usize) -> Slot,
) -> Vec<Slot> {
    let b = backend::current();
    let mut dom: Vec<NodeId> = old.iter().map(|s| s.node).collect();
    let mut used = vec![false; old.len()];
    for &i in plan.iter().flatten() {
        used[i] = true;
    }
    let mut removed: HashSet<NodeId> = HashSet::new();
    for (slot, used) in old.iter().zip(&used) {
        if !used {
            b.remove(slot.node);
            removed.insert(slot.node);
            dispose(slot.owner);
        }
    }
    dom.retain(|n| !removed.contains(n));

    let next: Vec<Slot> = plan
        .iter()
        .enumerate()
        .map(|(i, reuse)| match reuse {
            Some(old_i) => old[*old_i],
            None => build(i),
        })
        .collect();

    // Tartibni moslash: faqat joyida bo'lmagan tugunlar ko'chiriladi.
    for (i, slot) in next.iter().enumerate() {
        if dom.get(i) == Some(&slot.node) {
            continue;
        }
        if let Some(pos) = dom.iter().position(|n| *n == slot.node) {
            dom.remove(pos);
        }
        match dom.get(i) {
            Some(&before) => b.insert_before(region, slot.node, before),
            None => b.append_child(region, slot.node),
        }
        dom.insert(i, slot.node);
    }
    next
}
