//! # Platforma qatlami
//!
//! Nur hech qachon DOM yoki OS API'ni to'g'ridan-to'g'ri chaqirmaydi — faqat shu
//! [`Backend`] trait orqali. Yangi platforma qo'shish = shu traitni amalga oshirish:
//!
//! - [`crate::web`] — brauzer (WebAssembly + kichik JS ko'prik)
//! - [`crate::mock`] — xotiradagi daraxt: testlar va server tomonda HTML render
//! - kelajakda: Windows / macOS / Linux / Android / iOS uchun native backendlar

use std::cell::RefCell;
use std::rc::Rc;

/// Platformadagi tugun (element yoki matn) identifikatori.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct NodeId(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LogLevel {
    Info = 0,
    Warn = 1,
    Error = 2,
}

pub trait Backend {
    fn create_element(&self, tag: &str) -> NodeId;
    fn create_text(&self, text: &str) -> NodeId;
    fn set_text(&self, node: NodeId, text: &str);
    fn set_attribute(&self, node: NodeId, name: &str, value: &str);
    fn remove_attribute(&self, node: NodeId, name: &str);
    /// Element xossasi (`value` kabi) — atributdan farqli, joriy holatni o'zgartiradi.
    fn set_property(&self, node: NodeId, name: &str, value: &str);
    fn set_bool_property(&self, node: NodeId, name: &str, value: bool);
    fn set_style(&self, node: NodeId, name: &str, value: &str);
    fn append_child(&self, parent: NodeId, child: NodeId);
    fn insert_before(&self, parent: NodeId, child: NodeId, before: NodeId);
    /// Tugunni otasidan ajratadi.
    fn remove(&self, node: NodeId);
    /// Voqea kelganda [`crate::events::dispatch`] `callback` bilan chaqirilishi kerak.
    fn listen(&self, node: NodeId, event: &str, callback: u32);
    fn focus(&self, node: NodeId);
    /// Tugun boshqa ishlatilmaydi — platforma resursini bo'shatish mumkin.
    fn release(&self, node: NodeId);
    /// `ms` millisekunddan keyin `callback`ni bir marta chaqiradi.
    fn set_timeout(&self, ms: u32, callback: u32);
    fn query(&self, selector: &str) -> Option<NodeId>;
    fn add_stylesheet(&self, css: &str);
    fn storage_get(&self, key: &str) -> Option<String>;
    fn storage_set(&self, key: &str, value: &str);
    fn log(&self, level: LogLevel, message: &str);
    /// Foydalanuvchining mahalliy sanasi: `"YYYY-MM-DD"`.
    fn today(&self) -> String;
    /// Matnni foydalanuvchiga fayl sifatida beradi (web'da — yuklab olish).
    fn save_file(&self, name: &str, mime: &str, content: &str);
    /// Hujjat sarlavhasi (web'da `document.title`, native'da oyna nomi).
    fn set_title(&self, _title: &str) {}

    // ───────── Navigatsiya tarixi (web'da History API) ─────────

    /// Tarixga yozuv qo'shadi (`replace` bo'lsa — joriysini almashtiradi).
    /// `url` — masalan `"#/vazifa/3"`; bo'sh satr — ilovaning bosh manzili.
    fn history_push(&self, url: &str, state: u32, replace: bool);
    /// `steps` qadam orqaga. Platforma keyinroq `history_listen` callback'ini chaqiradi.
    fn history_back(&self, steps: u32);
    /// Joriy manzil (`#/...` qismi, bo'lmasa bo'sh satr).
    fn location(&self) -> String;
    /// Foydalanuvchi orqaga/oldinga o'tganda `callback` chaqiriladi:
    /// `Event::value` — yozuv holati (`state`, bo'lmasa bo'sh), `Event::key` — manzil.
    /// `0` — tinglashni to'xtatish.
    fn history_listen(&self, callback: u32);
}

thread_local! {
    static CURRENT: RefCell<Option<Rc<dyn Backend>>> = const { RefCell::new(None) };
}

/// Joriy oqim uchun backendni o'rnatadi.
pub fn install(backend: Rc<dyn Backend>) {
    CURRENT.with(|c| *c.borrow_mut() = Some(backend));
}

/// Joriy backend. Qulf darhol bo'shatiladi — qayta kirish (reentrancy) xavfsiz.
pub fn current() -> Rc<dyn Backend> {
    CURRENT.with(|c| {
        c.borrow()
            .clone()
            .expect("nur: backend o'rnatilmagan (nur::start! yoki mock::MockBackend::install())")
    })
}
