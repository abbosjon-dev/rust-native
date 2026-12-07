//! Dialog oynalari — Flutter'dagi `showDialog` va `AlertDialog`.
//!
//! ```ignore
//! show_dialog(move |dialog| {
//!     AlertDialog::new()
//!         .icon(Icons::DELETE)
//!         .title("Vazifani o'chirasizmi?")
//!         .content("Bu amalni ortga qaytarib bo'lmaydi.")
//!         .actions((
//!             TextButton::new("Bekor qilish").on_pressed(move || dialog.close()),
//!             FilledButton::new("O'chirish").on_pressed(move || {
//!                 delete();
//!                 dialog.close();
//!             }),
//!         ))
//! });
//! ```
//!
//! Dialog ochiq paytda orqadagi sahifa `inert` bo'ladi (Tab bilan ham, sichqoncha
//! bilan ham unga yetib bo'lmaydi), `Escape` yoki fonni bosish dialogni yopadi.

use std::cell::RefCell;
use std::rc::Rc;

use super::icon::{Icon, IconData};
use super::{Child, Children, lazy};
use crate::flow::each;
use crate::reactive::{Signal, provide_context, signal, use_context};
use crate::view::{View, Widget, el, text};

type DialogBuilder = Box<dyn FnOnce(DialogRef) -> View>;

#[derive(Clone)]
struct Entry {
    id: u64,
    build: Rc<RefCell<Option<DialogBuilder>>>,
}

impl PartialEq for Entry {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

/// Ochiq dialoglar steki. `nur::mount` o'rnatadi va ekranga chiqaradi.
#[derive(Clone, Copy)]
pub(crate) struct Dialogs {
    open: Signal<Vec<Entry>>,
    seq: Signal<u64>,
}

impl Dialogs {
    pub(crate) fn install() {
        provide_context(Dialogs {
            open: signal(Vec::new()),
            seq: signal(0),
        });
    }

    pub(crate) fn of() -> Dialogs {
        use_context::<Dialogs>().expect(
            "nur: dialoglar xizmati topilmadi — ilova nur::mount/start! orqali ishga tushirilganmi?",
        )
    }

    /// Kamida bitta dialog ochiqmi (reaktiv).
    pub(crate) fn any_open(self) -> bool {
        self.open.with(|o| !o.is_empty())
    }

    pub(crate) fn host(self) -> View {
        let open = self.open;
        each(
            move || open.get(),
            |e: &Entry| e.id,
            move |entry: Entry| {
                let dialog = DialogRef {
                    dialogs: self,
                    id: entry.id,
                };
                provide_context(dialog);
                let build = entry.build.borrow_mut().take();
                match build {
                    Some(build) => build(dialog),
                    None => ().into_view(),
                }
            },
        )
    }
}

/// Ochiq dialogga havola: uni yopish uchun. `Copy`.
#[derive(Clone, Copy)]
pub struct DialogRef {
    dialogs: Dialogs,
    id: u64,
}

impl DialogRef {
    /// Dialogni yopadi (allaqachon yopilgan bo'lsa — hech narsa qilmaydi).
    pub fn close(&self) {
        let id = self.id;
        if self.is_open_untracked() {
            self.dialogs.open.update(|o| o.retain(|e| e.id != id));
        }
    }

    /// Hali ochiqmi (reaktiv).
    pub fn is_open(&self) -> bool {
        self.dialogs
            .open
            .with(|o| o.iter().any(|e| e.id == self.id))
    }

    fn is_open_untracked(&self) -> bool {
        self.dialogs
            .open
            .with_untracked(|o| o.iter().any(|e| e.id == self.id))
    }

    /// Shu widget joylashgan dialog.
    pub fn of() -> Option<DialogRef> {
        use_context::<DialogRef>()
    }
}

/// Dialog ochadi. `builder` dialog havolasini oladi — tugmalar uni yopishi uchun.
/// Odatda [`AlertDialog`] yoki [`Dialog`] qaytaradi.
pub fn show_dialog<W: Widget + 'static>(
    builder: impl FnOnce(DialogRef) -> W + 'static,
) -> DialogRef {
    let dialogs = Dialogs::of();
    let id = dialogs.seq.update(|s| {
        *s += 1;
        *s
    });
    let build: DialogBuilder = Box::new(move |dialog| builder(dialog).into_view());
    dialogs.open.update(|o| {
        o.push(Entry {
            id,
            build: Rc::new(RefCell::new(Some(build))),
        })
    });
    DialogRef { dialogs, id }
}

/// Asosiy dialog oynasi: qorong'ilashgan fon ustida markazdagi panel.
/// Ichiga istalgan widget joylash mumkin.
pub struct Dialog {
    child: Option<Child>,
    dismissible: bool,
    label: Option<String>,
    max_width: u32,
}

impl Default for Dialog {
    fn default() -> Self {
        Self {
            child: None,
            dismissible: true,
            label: None,
            max_width: 420,
        }
    }
}

impl Dialog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(lazy(child));
        self
    }

    /// `false` — fonni bosish yoki `Escape` dialogni yopmaydi (standart: `true`).
    pub fn dismissible(mut self, dismissible: bool) -> Self {
        self.dismissible = dismissible;
        self
    }

    /// Ekran o'quvchilar uchun nom.
    pub fn semantic_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Eng katta kenglik (px, standart 420).
    pub fn max_width(mut self, px: u32) -> Self {
        self.max_width = px;
        self
    }
}

impl Widget for Dialog {
    fn into_view(self) -> View {
        modal(
            Placement::Center,
            self.child,
            self.dismissible,
            self.label,
            Some(self.max_width),
        )
    }
}

/// Modal panel qayerda joylashadi.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Placement {
    Center,
    Bottom,
    Start,
}

/// Barcha modal oynalar uchun umumiy asos: fon, panel, Escape, fokus tuzog'i.
fn modal(
    placement: Placement,
    child: Option<Child>,
    dismissible: bool,
    label: Option<String>,
    max_width: Option<u32>,
) -> View {
    let dialog = DialogRef::of();
    let (layer_class, panel_class) = match placement {
        Placement::Center => ("nur-dialog-layer", "nur-dialog"),
        Placement::Bottom => ("nur-dialog-layer nur-dialog-layer--bottom", "nur-sheet"),
        Placement::Start => ("nur-dialog-layer nur-dialog-layer--start", "nur-drawer"),
    };
    let mut barrier = el("div")
        .class("nur-dialog-barrier")
        .attr("aria-hidden", "true");
    // Panel birinchi fokuslanadi: ichidagi `autofocus` maydonlar undan keyin oladi.
    let mut panel = el("div")
        .class(panel_class)
        .attr("role", "dialog")
        .attr("aria-modal", "true")
        .attr("tabindex", "-1")
        .focused();
    if let Some(px) = max_width {
        panel = panel.style("max-width", format!("{px}px"));
    }
    if let Some(label) = label {
        panel = panel.aria_label(label);
    }
    if let (true, Some(dialog)) = (dismissible, dialog) {
        barrier = barrier.on_click(move || dialog.close());
        panel = panel.on_escape(move || dialog.close());
    }
    if placement == Placement::Bottom {
        panel = panel.child(
            el("div")
                .class("nur-sheet__handle")
                .attr("aria-hidden", "true"),
        );
    }
    if let Some(child) = child {
        panel = panel.child(child());
    }
    // Fokus tuzog'i: Tab panel chegarasidan chiqsa, fokus panelga qaytadi.
    let target = panel.node();
    let guard = || {
        el("div")
            .class("nur-focus-guard")
            .attr("tabindex", "0")
            .attr("aria-hidden", "true")
            .on("focus", move |_| crate::backend::current().focus(target))
    };
    el("div")
        .class(layer_class)
        .child(barrier)
        .child(guard())
        .child(panel)
        .child(guard())
        .into_view()
}

/// Ekran pastidan chiqadigan panel — Flutter'dagi `showModalBottomSheet`.
///
/// ```ignore
/// show_bottom_sheet(|sheet| {
///     Column::new().children((
///         ListTile::new().title(Text::new("Ulashish")).on_tap(move || sheet.close()),
///         ListTile::new().title(Text::new("O'chirish")).on_tap(move || sheet.close()),
///     ))
/// });
/// ```
pub fn show_bottom_sheet<W: Widget + 'static>(
    builder: impl FnOnce(DialogRef) -> W + 'static,
) -> DialogRef {
    show_dialog(move |sheet| BottomSheet::new().child(builder(sheet)))
}

/// Pastki panel widgeti (odatda [`show_bottom_sheet`] o'zi o'raydi).
pub struct BottomSheet {
    child: Option<Child>,
    dismissible: bool,
    label: Option<String>,
}

impl Default for BottomSheet {
    fn default() -> Self {
        Self {
            child: None,
            dismissible: true,
            label: None,
        }
    }
}

impl BottomSheet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(lazy(child));
        self
    }

    pub fn dismissible(mut self, dismissible: bool) -> Self {
        self.dismissible = dismissible;
        self
    }

    pub fn semantic_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl Widget for BottomSheet {
    fn into_view(self) -> View {
        modal(
            Placement::Bottom,
            self.child,
            self.dismissible,
            self.label,
            None,
        )
    }
}

/// Chap tomondan chiqadigan menyu paneli. [`super::Scaffold::drawer`] bilan ishlatiladi:
/// `AppBar` bosh sahifada o'zi "Menyu" tugmasini qo'yadi.
#[derive(Default)]
pub struct Drawer {
    header: Option<Child>,
    children: Vec<Child>,
}

impl Drawer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Yuqoridagi sarlavha qismi (logotip, nom).
    pub fn header(mut self, header: impl Widget + 'static) -> Self {
        self.header = Some(lazy(header));
        self
    }

    /// Menyu bandlari (odatda `ListTile`lar).
    pub fn children(mut self, children: impl Children) -> Self {
        children.collect_into(&mut self.children);
        self
    }
}

impl Widget for Drawer {
    fn into_view(self) -> View {
        let Drawer { header, children } = self;
        let body: Child = Box::new(move || {
            let mut root = el("nav").class("nur-drawer__body");
            if let Some(header) = header {
                root = root.child(el("div").class("nur-drawer__header").child(header()));
            }
            for child in children {
                root = root.child(child());
            }
            root.into_view()
        });
        modal(
            Placement::Start,
            Some(body),
            true,
            Some("Menyu".to_owned()),
            None,
        )
    }
}

/// Ogohlantirish/tasdiqlash dialogi: belgi, sarlavha, matn va tugmalar.
#[derive(Default)]
pub struct AlertDialog {
    icon: Option<IconData>,
    danger: bool,
    title: Option<String>,
    content: Option<Child>,
    actions: Vec<Child>,
    dismissible: Option<bool>,
}

impl AlertDialog {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sarlavha ustidagi belgi.
    pub fn icon(mut self, icon: IconData) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Xavfli amal (o'chirish) — belgi qizil rangda.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Asosiy matn yoki istalgan widget (masalan, `TextField`).
    pub fn content(mut self, content: impl Widget + 'static) -> Self {
        self.content = Some(lazy(content));
        self
    }

    /// Pastdagi tugmalar (o'ngga tekislanadi): bitta widget yoki tuple.
    pub fn actions(mut self, actions: impl Children) -> Self {
        actions.collect_into(&mut self.actions);
        self
    }

    pub fn dismissible(mut self, dismissible: bool) -> Self {
        self.dismissible = Some(dismissible);
        self
    }
}

impl Widget for AlertDialog {
    fn into_view(self) -> View {
        let AlertDialog {
            icon,
            danger,
            title,
            content,
            actions,
            dismissible,
        } = self;
        let mut dialog = Dialog::new().dismissible(dismissible.unwrap_or(true));
        if let Some(t) = &title {
            dialog = dialog.semantic_label(t.clone());
        }
        let body = move || {
            let mut root = el("div").class("nur-alert");
            if let Some(icon) = icon {
                root = root.child(
                    el("div")
                        .class("nur-alert__icon")
                        .class(if danger {
                            "nur-alert__icon--danger"
                        } else {
                            ""
                        })
                        .child(Icon::new(icon).size(24)),
                );
            }
            if let Some(t) = title {
                root = root.child(el("h2").class("nur-alert__title").child(text(t)));
            }
            if let Some(content) = content {
                root = root.child(el("div").class("nur-alert__content").child(content()));
            }
            if !actions.is_empty() {
                let mut row = el("div").class("nur-alert__actions");
                for action in actions {
                    row = row.child(action());
                }
                root = root.child(row);
            }
            root
        };
        dialog.child(Builder(Some(Box::new(body)))).into_view()
    }
}

/// Bir martalik quruvchi — `FnOnce` ni widgetga aylantiradi.
struct Builder(Option<Box<dyn FnOnce() -> crate::view::El>>);

impl Widget for Builder {
    fn into_view(mut self) -> View {
        match self.0.take() {
            Some(f) => f().into_view(),
            None => ().into_view(),
        }
    }
}
