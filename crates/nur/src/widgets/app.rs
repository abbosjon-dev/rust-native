//! Ilova ildizi — Flutter'dagi `MaterialApp`: mavzu rejimi, bosh sahifa va yo'nalishlar.
//!
//! ```ignore
//! App::new()
//!     .theme_mode(store.theme)
//!     .home(HomePage { store })
//!     .route("/vazifa/:id", move |args| TaskPage { store, id: args.parse("id").unwrap_or(0) })
//! ```

use std::rc::Rc;

use super::navigator::{Navigator, RouteArgs};
use super::{Child, lazy};
use crate::reactive::{Signal, effect, use_context};
use crate::theme::ThemeMode;
use crate::view::{View, Widget};

/// Ilova bo'ylab mavzu rejimi. `nur::mount` o'rnatadi va ildiz elementga qo'llaydi.
#[derive(Clone, Copy)]
pub(crate) struct RootTheme(pub(crate) Signal<ThemeMode>);

/// Berilgan signalni ilova mavzusiga ulaydi.
pub(crate) fn follow_theme(mode: Signal<ThemeMode>) {
    if let Some(RootTheme(root)) = use_context::<RootTheme>() {
        effect(move || root.set_if_changed(mode.get()));
    }
}

type RouteFn = Rc<dyn Fn(&RouteArgs) -> View>;

/// Ilova ildizi: [`Navigator`] + mavzu. Bosh sahifa `home`, qolganlari `route`.
#[derive(Default)]
pub struct App {
    home: Option<Child>,
    routes: Vec<(String, RouteFn)>,
    theme_mode: Option<Signal<ThemeMode>>,
    sync_url: Option<bool>,
}

impl App {
    pub fn new() -> Self {
        Self::default()
    }

    /// Bosh sahifa (`/`).
    pub fn home(mut self, home: impl Widget + 'static) -> Self {
        self.home = Some(lazy(home));
        self
    }

    /// Nomli yo'nalish: `"/vazifa/:id"`.
    pub fn route<W: Widget + 'static>(
        mut self,
        pattern: &str,
        builder: impl Fn(RouteArgs) -> W + 'static,
    ) -> Self {
        let builder: RouteFn = Rc::new(move |args: &RouteArgs| builder(args.clone()).into_view());
        self.routes.push((pattern.to_owned(), builder));
        self
    }

    /// Yorug'/qorong'i rejim (standart: tizim sozlamasi).
    pub fn theme_mode(mut self, mode: Signal<ThemeMode>) -> Self {
        self.theme_mode = Some(mode);
        self
    }

    /// Brauzer manzili bilan sinxronlash (standart: ha).
    pub fn sync_url(mut self, sync: bool) -> Self {
        self.sync_url = Some(sync);
        self
    }
}

impl Widget for App {
    fn into_view(self) -> View {
        if let Some(mode) = self.theme_mode {
            follow_theme(mode);
        }
        let home = self.home.unwrap_or_else(|| lazy(()));
        let mut nav = Navigator::new(Lazy(Some(home))).with_routes(self.routes);
        if let Some(sync) = self.sync_url {
            nav = nav.sync_url(sync);
        }
        nav.into_view()
    }
}

/// Tayyor `Child`ni widget sifatida uzatish uchun.
struct Lazy(Option<Child>);

impl Widget for Lazy {
    fn into_view(mut self) -> View {
        match self.0.take() {
            Some(child) => child(),
            None => ().into_view(),
        }
    }
}
