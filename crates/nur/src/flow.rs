//! # Boshqaruv oqimi: shartli va ro'yxatli ko'rinishlar
//!
//! Har bir tarmoq/element o'z owner'ida quriladi, shuning uchun u ekrandan
//! olinganda uning signallari, effektlari, voqealari va tugunlari to'liq tozalanadi.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use crate::backend::{self, LogLevel, NodeId};
use crate::reactive::{Owner, current_owner, dispose, effect, scope_in, untrack};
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

/// Shart rost bo'lganda ko'rsatadi, aks holda hech narsa.
pub fn when<A: Widget>(cond: impl Fn() -> bool + 'static, then: impl Fn() -> A + 'static) -> View {
    show(cond, then, || ())
}

struct Entry<T, K> {
    key: K,
    item: T,
    owner: Owner,
    node: NodeId,
}

/// Kalitli ro'yxat. Faqat o'zgargan elementlar qayta quriladi, qolganlari
/// joyida qoladi yoki minimal DOM amallari bilan ko'chiriladi.
///
/// - `items` — reaktiv ro'yxat manbai
/// - `key` — har bir element uchun noyob kalit
/// - `render` — bitta elementni chizadi (element qiymati o'zgarsa qayta chaqiriladi)
pub fn each<T, K, V>(
    items: impl Fn() -> Vec<T> + 'static,
    key: impl Fn(&T) -> K + 'static,
    render: impl Fn(T) -> V + 'static,
) -> View
where
    T: Clone + PartialEq + 'static,
    K: Eq + Hash + Clone + 'static,
    V: Widget,
{
    let region = create_node("nur-r");
    let parent = current_owner();
    let mut entries: Vec<Entry<T, K>> = Vec::new();

    effect(move || {
        let next_items = items();
        untrack(|| {
            let b = backend::current();
            let build = |key: K, item: T| {
                let (owner, view) = scope_in(parent, || render(item.clone()).into_view());
                Entry {
                    key,
                    item,
                    owner,
                    node: view.node(),
                }
            };

            // Hozirgi DOM tartibi va kalit bo'yicha eski elementlar.
            // Xaritalar faqat `kalit → indeks` saqlaydi: shunda bir xil kalit turidagi
            // (masalan, `u64`) barcha ro'yxatlar bitta hash-jadval kodidan foydalanadi.
            let mut dom: Vec<NodeId> = entries.iter().map(|e| e.node).collect();
            let mut old: Vec<Option<Entry<T, K>>> = entries.drain(..).map(Some).collect();
            let old_index: HashMap<K, usize> = old
                .iter()
                .enumerate()
                .filter_map(|(i, e)| e.as_ref().map(|e| (e.key.clone(), i)))
                .collect();
            let mut removed: HashSet<NodeId> = HashSet::new();
            let mut seen: HashSet<K> = HashSet::with_capacity(next_items.len());
            let mut next: Vec<Entry<T, K>> = Vec::with_capacity(next_items.len());

            for item in next_items {
                let k = key(&item);
                if !seen.insert(k.clone()) {
                    b.log(
                        LogLevel::Warn,
                        "nur::each: takroriy kalit, element o'tkazib yuborildi",
                    );
                    continue;
                }
                match old_index.get(&k).and_then(|&i| old[i].take()) {
                    Some(e) if e.item == item => next.push(e),
                    Some(e) => {
                        b.remove(e.node);
                        removed.insert(e.node);
                        dispose(e.owner);
                        next.push(build(k, item));
                    }
                    None => next.push(build(k, item)),
                }
            }
            for e in old.into_iter().flatten() {
                b.remove(e.node);
                removed.insert(e.node);
                dispose(e.owner);
            }
            dom.retain(|n| !removed.contains(n));

            // Tartibni moslash: faqat joyida bo'lmagan tugunlar ko'chiriladi.
            for (i, e) in next.iter().enumerate() {
                if dom.get(i) == Some(&e.node) {
                    continue;
                }
                if let Some(pos) = dom.iter().position(|n| *n == e.node) {
                    dom.remove(pos);
                }
                match dom.get(i) {
                    Some(&before) => b.insert_before(region, e.node, before),
                    None => b.append_child(region, e.node),
                }
                dom.insert(i, e.node);
            }
            entries = next;
        });
    });
    View::from_node(region)
}
