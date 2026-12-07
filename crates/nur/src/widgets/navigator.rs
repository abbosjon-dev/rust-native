//! Sahifalar orasida o'tish — Flutter'dagi `Navigator`.
//!
//! Sahifalar stek ko'rinishida saqlanadi: yangi sahifa ustiga qo'yiladi, pastdagilari
//! yashiriladi, lekin holati (yozilgan matn, signallar) saqlanib qoladi. Web'da
//! brauzerning "Orqaga"/"Oldinga" tugmalari va manzil satri (`#/vazifa/3`) bilan
//! sinxron ishlaydi: sahifaga to'g'ridan-to'g'ri havola berish mumkin.
//!
//! ```ignore
//! Navigator::new(HomePage)
//!     .route("/vazifa/:id", |args| TaskPage { id: args.parse("id").unwrap_or(0) })
//!
//! // Istalgan widget ichida (build paytida oling):
//! let nav = Navigator::of();
//! FilledButton::new("Ochish").on_pressed(move || { nav.push_named("/vazifa/3"); })
//! IconButton::new(Icons::ADD).on_pressed(move || nav.push(|| NewTaskPage))
//! ```

use std::cell::RefCell;
use std::rc::Rc;
use std::str::FromStr;

use super::button::IconButton;
use super::icon::Icons;
use super::{Child, lazy};
use crate::backend::{self, LogLevel};
use crate::events::{self, Event};
use crate::flow::each;
use crate::reactive::{Signal, on_cleanup, provide_context, signal, use_context};
use crate::view::{View, Widget, el};

/// Nomli yo'nalish argumentlari: `/vazifa/:id` → `args.param("id")`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RouteArgs {
    path: String,
    params: Vec<(String, String)>,
}

impl RouteArgs {
    /// To'liq yo'l, masalan `/vazifa/3`.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// `:nom` o'rnidagi qiymat.
    pub fn param(&self, name: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// Qiymatni kerakli turga o'giradi: `args.parse::<u64>("id")`.
    pub fn parse<T: FromStr>(&self, name: &str) -> Option<T> {
        self.param(name)?.parse().ok()
    }
}

type RouteBuilder = Rc<dyn Fn(&RouteArgs) -> View>;

enum Segment {
    Literal(String),
    Param(String),
}

struct Route {
    segments: Vec<Segment>,
    builder: RouteBuilder,
}

fn split(path: &str) -> impl Iterator<Item = &str> {
    path.split('/').filter(|s| !s.is_empty())
}

impl Route {
    fn new(pattern: &str, builder: RouteBuilder) -> Self {
        let segments = split(pattern)
            .map(|s| match s.strip_prefix(':') {
                Some(name) => Segment::Param(name.to_owned()),
                None => Segment::Literal(s.to_owned()),
            })
            .collect();
        Self { segments, builder }
    }

    fn matches(&self, path: &str) -> Option<RouteArgs> {
        let parts: Vec<&str> = split(path).collect();
        if parts.len() != self.segments.len() {
            return None;
        }
        let mut params = Vec::new();
        for (segment, part) in self.segments.iter().zip(&parts) {
            match segment {
                Segment::Literal(l) if l == part => {}
                Segment::Literal(_) => return None,
                Segment::Param(name) => params.push((name.clone(), decode(part))),
            }
        }
        Some(RouteArgs {
            path: normalize(path),
            params,
        })
    }
}

/// `%20` kabi kodlangan belgilarni ochadi (manzil satridan kelgan yo'llar uchun).
fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        match (bytes[i], bytes.get(i + 1), bytes.get(i + 2)) {
            (b'%', Some(&h), Some(&l)) if hex(h).is_some() && hex(l).is_some() => {
                out.push((hex(h).unwrap_or(0) * 16 + hex(l).unwrap_or(0)) as u8);
                i += 3;
            }
            (b, ..) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn normalize(path: &str) -> String {
    let parts: Vec<&str> = split(path).collect();
    format!("/{}", parts.join("/"))
}

/// Yo'l → brauzer manzili. Bosh sahifa — toza manzil (`#` siz).
fn url_of(path: &str) -> String {
    if path == "/" {
        String::new()
    } else {
        format!("#{path}")
    }
}

/// Manzil → yo'l: `#/vazifa/3` → `/vazifa/3`, bo'sh → `/`.
fn path_of(url: &str) -> String {
    normalize(url.strip_prefix('#').unwrap_or(url))
}

type PageBuilder = Rc<RefCell<Option<Child>>>;

thread_local! {
    /// Brauzer manzili bilan ishlaydigan asosiy navigator (va uni o'rnatgan tinglovchi ID'si).
    static ROOT: std::cell::Cell<Option<(u32, NavigatorState)>> = const { std::cell::Cell::new(None) };
}

#[derive(Clone)]
struct Page {
    id: u64,
    path: String,
    build: PageBuilder,
}

impl PartialEq for Page {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

/// Navigator boshqaruvchisi. `Copy` — tugma ishlovchilariga bemalol uzatiladi.
#[derive(Clone, Copy)]
pub struct NavigatorState {
    pages: Signal<Vec<Page>>,
    seq: Signal<u64>,
    routes: Signal<Rc<Vec<Route>>>,
    sync_url: bool,
}

impl NavigatorState {
    /// Yangi sahifani ochadi (manzil o'zgarmaydi).
    pub fn push<W: Widget + 'static>(&self, page: impl FnOnce() -> W + 'static) {
        let path = self.current_path_untracked();
        self.push_page(path, Box::new(move || page().into_view()), true);
    }

    /// Nomli yo'nalishni ochadi: `nav.push_named("/vazifa/3")`.
    /// Bunday yo'nalish bo'lmasa — `false`.
    pub fn push_named(&self, path: &str) -> bool {
        match self.resolve(path) {
            Some((args, builder)) => {
                let path = args.path.clone();
                self.push_page(path, Box::new(move || builder(&args)), true);
                true
            }
            None => {
                backend::current().log(
                    LogLevel::Warn,
                    &format!("nur::Navigator: '{path}' yo'nalishi topilmadi"),
                );
                false
            }
        }
    }

    /// Yuqoridagi sahifani yopadi. Bosh sahifada — `false`.
    pub fn pop(&self) -> bool {
        self.pop_many(1) == 1
    }

    /// Bosh sahifagacha qaytadi.
    pub fn pop_to_root(&self) {
        let depth = self.depth_untracked();
        self.pop_many(depth);
    }

    /// Orqaga qaytish mumkinmi (reaktiv).
    pub fn can_pop(&self) -> bool {
        self.pages.with(|p| p.len() > 1)
    }

    /// Ochiq sahifalar soni, bosh sahifa bilan (reaktiv).
    pub fn len(&self) -> usize {
        self.pages.with(Vec::len)
    }

    /// Navigator hech qachon bo'sh bo'lmaydi — bosh sahifa doim bor.
    pub fn is_empty(&self) -> bool {
        false
    }

    /// Yuqoridagi sahifaning yo'li (reaktiv).
    pub fn current_path(&self) -> String {
        self.pages
            .with(|p| p.last().map(|p| p.path.clone()))
            .unwrap_or_else(|| "/".to_owned())
    }

    fn current_path_untracked(&self) -> String {
        self.pages
            .with_untracked(|p| p.last().map(|p| p.path.clone()))
            .unwrap_or_else(|| "/".to_owned())
    }

    fn depth_untracked(&self) -> usize {
        self.pages.with_untracked(|p| p.len().saturating_sub(1))
    }

    fn resolve(&self, path: &str) -> Option<(RouteArgs, RouteBuilder)> {
        let routes = self.routes.get_untracked();
        routes
            .iter()
            .find_map(|r| r.matches(path).map(|args| (args, r.builder.clone())))
    }

    fn push_page(&self, path: String, build: Child, record: bool) {
        let id = self.seq.update(|s| {
            *s += 1;
            *s
        });
        let url = url_of(&path);
        let page = Page {
            id,
            path,
            build: Rc::new(RefCell::new(Some(build))),
        };
        let depth = self.pages.update(|p| {
            p.push(page);
            p.len() - 1
        });
        if record && self.sync_url {
            backend::current().history_push(&url, depth as u32, false);
        }
    }

    fn pop_many(&self, n: usize) -> usize {
        let n = n.min(self.depth_untracked());
        if n == 0 {
            return 0;
        }
        self.pages.update(|p| p.truncate(p.len() - n));
        if self.sync_url {
            backend::current().history_back(n as u32);
        }
        n
    }

    /// Brauzerda "Orqaga"/"Oldinga" bosildi yoki manzil qo'lda o'zgartirildi.
    fn on_popstate(&self, event: &Event) {
        let path = path_of(&event.key);
        let len = self.pages.with_untracked(Vec::len);
        let b = backend::current();
        match event.value.parse::<usize>() {
            // Orqaga: ortiqcha sahifalarni yopamiz (tarix allaqachon to'g'ri).
            Ok(depth) if depth + 1 < len => self.pages.update(|p| p.truncate(depth + 1)),
            Ok(depth) if depth + 1 == len => {}
            // Oldinga: nomli sahifani qayta quramiz, nomsizini qurib bo'lmaydi — qaytamiz.
            Ok(_) => match self.resolve(&path) {
                Some((args, builder)) if path != "/" => {
                    self.push_page(path, Box::new(move || builder(&args)), false);
                    b.history_push(&event.key, len as u32, true);
                }
                _ => b.history_back(1),
            },
            // Holatsiz yozuv: foydalanuvchi manzilni o'zi yozdi.
            Err(_) => {
                if path == "/" {
                    if len > 1 {
                        self.pages.update(|p| p.truncate(1));
                    }
                    b.history_push("", 0, true);
                } else if self.current_path_untracked() == path {
                    b.history_push(&event.key, (len - 1) as u32, true);
                } else if let Some((args, builder)) = self.resolve(&path) {
                    self.push_page(path, Box::new(move || builder(&args)), false);
                    b.history_push(&event.key, len as u32, true);
                } else {
                    b.log(
                        LogLevel::Warn,
                        &format!("nur::Navigator: '{path}' yo'nalishi topilmadi"),
                    );
                    let top = self.current_path_untracked();
                    b.history_push(&url_of(&top), (len - 1) as u32, true);
                }
            }
        }
    }
}

/// Joriy sahifa haqida ma'lumot (har bir sahifa o'z nusxasini oladi).
#[derive(Clone)]
pub struct RouteInfo {
    /// 0 — bosh sahifa.
    pub depth: usize,
    pub path: String,
    pub navigator: NavigatorState,
}

impl RouteInfo {
    /// Shu widget joylashgan sahifa.
    pub fn of() -> Option<RouteInfo> {
        use_context::<RouteInfo>()
    }
}

/// Sahifalar steki. Odatda [`super::App`] orqali ishlatiladi.
pub struct Navigator {
    home: Child,
    routes: Vec<Route>,
    sync_url: Option<bool>,
}

impl Navigator {
    /// `home` — bosh sahifa (yo'li `/`).
    pub fn new(home: impl Widget + 'static) -> Self {
        Self {
            home: lazy(home),
            routes: Vec::new(),
            sync_url: None,
        }
    }

    /// Nomli yo'nalish: `"/vazifa/:id"` — `:` bilan boshlangan qism parametr.
    pub fn route<W: Widget + 'static>(
        mut self,
        pattern: &str,
        builder: impl Fn(RouteArgs) -> W + 'static,
    ) -> Self {
        let builder: RouteBuilder =
            Rc::new(move |args: &RouteArgs| builder(args.clone()).into_view());
        self.routes.push(Route::new(pattern, builder));
        self
    }

    /// Brauzer manzili va tarixi bilan sinxronlash. Standart: eng tashqi navigator — ha,
    /// ichma-ich navigatorlar — yo'q.
    pub fn sync_url(mut self, sync: bool) -> Self {
        self.sync_url = Some(sync);
        self
    }

    /// Eng yaqin navigator. Build paytida oling va ishlovchilarga uzating.
    pub fn of() -> NavigatorState {
        Self::maybe_of().expect("nur: Navigator topilmadi — widget App/Navigator ichidami?")
    }

    /// Sahifa ichida — eng yaqin navigator; sahifadan tashqarida (dialog, drawer,
    /// bottom sheet) — ilovaning asosiy navigatori.
    pub fn maybe_of() -> Option<NavigatorState> {
        RouteInfo::of()
            .map(|r| r.navigator)
            .or_else(use_context::<NavigatorState>)
            .or_else(|| ROOT.with(|r| r.get()).map(|(_, nav)| nav))
    }

    pub(crate) fn with_routes(mut self, routes: Vec<(String, RouteBuilder)>) -> Self {
        for (pattern, builder) in routes {
            self.routes.push(Route::new(&pattern, builder));
        }
        self
    }
}

impl Widget for Navigator {
    fn into_view(self) -> View {
        let sync_url = self
            .sync_url
            .unwrap_or_else(|| use_context::<NavigatorState>().is_none());
        let state = NavigatorState {
            pages: signal(Vec::new()),
            seq: signal(0),
            routes: signal(Rc::new(self.routes)),
            sync_url,
        };
        provide_context(state);
        state.push_page("/".to_owned(), self.home, false);

        if sync_url {
            let b = backend::current();
            let start = b.location();
            b.history_push("", 0, true);
            let path = path_of(&start);
            if path != "/" {
                // To'g'ridan-to'g'ri havola: bosh sahifa + so'ralgan sahifa.
                if !state.push_named(&path) {
                    b.history_push("", 0, true);
                }
            }
            let id = events::register(move |e| state.on_popstate(e));
            b.history_listen(id);
            ROOT.with(|r| r.set(Some((id, state))));
            on_cleanup(move || {
                backend::current().history_listen(0);
                events::free(id);
                ROOT.with(|r| {
                    if r.get().is_some_and(|(owner, _)| owner == id) {
                        r.set(None);
                    }
                });
            });
        }

        let pages = state.pages;
        // O'tish yo'nalishi: yangi sahifa o'ngdan, orqaga qaytilganda — chapdan kiradi.
        let shown = std::cell::Cell::new(0usize);
        let direction = move || {
            let len = pages.with(Vec::len);
            let back = len < shown.replace(len);
            if back { "back" } else { "forward" }
        };
        el("div")
            .class("nur-navigator")
            .attr("data-dir", direction)
            .child(each(
                move || pages.get(),
                |page: &Page| page.id,
                move |page: Page| {
                    let id = page.id;
                    let depth = pages
                        .with_untracked(|p| p.iter().position(|x| x.id == id))
                        .unwrap_or(0);
                    provide_context(RouteInfo {
                        depth,
                        path: page.path.clone(),
                        navigator: state,
                    });
                    let content = page.build.borrow_mut().take();
                    let mut root = el("div").class("nur-page").bool_prop("hidden", move || {
                        pages.with(|p| p.last().map(|l| l.id) != Some(id))
                    });
                    if let Some(build) = content {
                        root = root.child(build());
                    }
                    root
                },
            ))
            .into_view()
    }
}

/// Orqaga qaytish tugmasi. [`super::AppBar`] uni ichki sahifalarda o'zi qo'yadi.
pub struct BackButton;

impl Widget for BackButton {
    fn into_view(self) -> View {
        match Navigator::maybe_of() {
            Some(nav) => IconButton::new(Icons::ARROW_BACK)
                .tooltip("Orqaga")
                .on_pressed(move || {
                    nav.pop();
                })
                .into_view(),
            None => IconButton::new(Icons::ARROW_BACK)
                .tooltip("Orqaga")
                .into_view(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_matching_and_params() {
        let r = Route::new("/vazifa/:id", Rc::new(|_: &RouteArgs| ().into_view()));
        let args = r.matches("/vazifa/42/").unwrap();
        assert_eq!(args.path(), "/vazifa/42");
        assert_eq!(args.parse::<u64>("id"), Some(42));
        assert!(r.matches("/vazifa").is_none());
        assert!(r.matches("/boshqa/1").is_none());
        let args = r.matches("vazifa/salom%20dunyo").unwrap();
        assert_eq!(args.param("id"), Some("salom dunyo"));
    }

    #[test]
    fn urls_and_paths() {
        assert_eq!(url_of("/"), "");
        assert_eq!(url_of("/a/b"), "#/a/b");
        assert_eq!(path_of(""), "/");
        assert_eq!(path_of("#/a//b/"), "/a/b");
        assert_eq!(decode("%D1%9E%"), "ў%");
    }
}
