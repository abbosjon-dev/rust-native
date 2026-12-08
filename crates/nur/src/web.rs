//! # Brauzer backendi (WebAssembly)
//!
//! Rust kodi `wasm32-unknown-unknown` mashina kodiga kompilyatsiya qilinadi.
//! DOM bilan aloqa `js/nur.js` dagi ~100 qatorli ko'prik orqali: Rust faqat
//! raqamlar (tugun ID) va UTF-8 baytlar uzatadi. wasm-bindgen ham, boshqa
//! kutubxona ham ishlatilmaydi.

use std::rc::Rc;

use crate::backend::{self, Backend, LogLevel, NodeId};
use crate::events::{self, Event};
use crate::theme::Theme;
use crate::view::Widget;

mod ffi {
    #[link(wasm_import_module = "nur")]
    unsafe extern "C" {
        pub fn create_element(tag: *const u8, tag_len: usize) -> u32;
        pub fn create_text(text: *const u8, text_len: usize) -> u32;
        pub fn set_text(node: u32, text: *const u8, text_len: usize);
        pub fn set_attribute(node: u32, k: *const u8, kl: usize, v: *const u8, vl: usize);
        pub fn remove_attribute(node: u32, k: *const u8, kl: usize);
        pub fn set_property(node: u32, k: *const u8, kl: usize, v: *const u8, vl: usize);
        pub fn set_bool_property(node: u32, k: *const u8, kl: usize, v: u32);
        pub fn set_style(node: u32, k: *const u8, kl: usize, v: *const u8, vl: usize);
        pub fn append_child(parent: u32, child: u32);
        pub fn insert_before(parent: u32, child: u32, before: u32);
        pub fn remove(node: u32);
        pub fn listen(node: u32, event: *const u8, event_len: usize, callback: u32);
        pub fn focus(node: u32);
        pub fn release(node: u32);
        pub fn set_timeout(ms: u32, callback: u32);
        pub fn query(selector: *const u8, selector_len: usize) -> u32;
        pub fn add_stylesheet(css: *const u8, css_len: usize);
        pub fn storage_get(k: *const u8, kl: usize, out_len: *mut usize) -> *mut u8;
        pub fn storage_set(k: *const u8, kl: usize, v: *const u8, vl: usize);
        pub fn log(level: u32, msg: *const u8, msg_len: usize);
        pub fn history_push(url: *const u8, url_len: usize, state: u32, replace: u32);
        pub fn history_back(steps: u32);
        pub fn location(out_len: *mut usize) -> *mut u8;
        pub fn history_listen(callback: u32);
        pub fn today(out_len: *mut usize) -> *mut u8;
        pub fn save_file(n: *const u8, nl: usize, m: *const u8, ml: usize, c: *const u8, cl: usize);
        pub fn set_title(t: *const u8, tl: usize);
    }
}

/// Brauzer backendi. Holatsiz — barcha ma'lumot JS tomonidagi tugunlar jadvalida.
pub struct WebBackend;

impl Backend for WebBackend {
    fn create_element(&self, tag: &str) -> NodeId {
        NodeId(unsafe { ffi::create_element(tag.as_ptr(), tag.len()) })
    }
    fn create_text(&self, text: &str) -> NodeId {
        NodeId(unsafe { ffi::create_text(text.as_ptr(), text.len()) })
    }
    fn set_text(&self, n: NodeId, text: &str) {
        unsafe { ffi::set_text(n.0, text.as_ptr(), text.len()) }
    }
    fn set_attribute(&self, n: NodeId, k: &str, v: &str) {
        unsafe { ffi::set_attribute(n.0, k.as_ptr(), k.len(), v.as_ptr(), v.len()) }
    }
    fn remove_attribute(&self, n: NodeId, k: &str) {
        unsafe { ffi::remove_attribute(n.0, k.as_ptr(), k.len()) }
    }
    fn set_property(&self, n: NodeId, k: &str, v: &str) {
        unsafe { ffi::set_property(n.0, k.as_ptr(), k.len(), v.as_ptr(), v.len()) }
    }
    fn set_bool_property(&self, n: NodeId, k: &str, v: bool) {
        unsafe { ffi::set_bool_property(n.0, k.as_ptr(), k.len(), v as u32) }
    }
    fn set_style(&self, n: NodeId, k: &str, v: &str) {
        unsafe { ffi::set_style(n.0, k.as_ptr(), k.len(), v.as_ptr(), v.len()) }
    }
    fn append_child(&self, parent: NodeId, child: NodeId) {
        unsafe { ffi::append_child(parent.0, child.0) }
    }
    fn insert_before(&self, parent: NodeId, child: NodeId, before: NodeId) {
        unsafe { ffi::insert_before(parent.0, child.0, before.0) }
    }
    fn remove(&self, n: NodeId) {
        unsafe { ffi::remove(n.0) }
    }
    fn listen(&self, n: NodeId, event: &str, callback: u32) {
        unsafe { ffi::listen(n.0, event.as_ptr(), event.len(), callback) }
    }
    fn focus(&self, n: NodeId) {
        unsafe { ffi::focus(n.0) }
    }
    fn release(&self, n: NodeId) {
        unsafe { ffi::release(n.0) }
    }
    fn set_timeout(&self, ms: u32, callback: u32) {
        unsafe { ffi::set_timeout(ms, callback) }
    }
    fn query(&self, selector: &str) -> Option<NodeId> {
        match unsafe { ffi::query(selector.as_ptr(), selector.len()) } {
            0 => None,
            id => Some(NodeId(id)),
        }
    }
    fn add_stylesheet(&self, css: &str) {
        unsafe { ffi::add_stylesheet(css.as_ptr(), css.len()) }
    }
    fn storage_get(&self, key: &str) -> Option<String> {
        let mut len = 0usize;
        let ptr = unsafe { ffi::storage_get(key.as_ptr(), key.len(), &mut len) };
        if ptr.is_null() {
            None
        } else {
            // SAFETY: JS buferni `nur_alloc(len)` orqali oldi va bizga egalikni qaytardi.
            Some(unsafe { take_string(ptr, len) })
        }
    }
    fn storage_set(&self, key: &str, value: &str) {
        unsafe { ffi::storage_set(key.as_ptr(), key.len(), value.as_ptr(), value.len()) }
    }
    fn log(&self, level: LogLevel, msg: &str) {
        unsafe { ffi::log(level as u32, msg.as_ptr(), msg.len()) }
    }
    fn history_push(&self, url: &str, state: u32, replace: bool) {
        unsafe { ffi::history_push(url.as_ptr(), url.len(), state, replace as u32) }
    }
    fn history_back(&self, steps: u32) {
        unsafe { ffi::history_back(steps) }
    }
    fn location(&self) -> String {
        let mut len = 0usize;
        let ptr = unsafe { ffi::location(&mut len) };
        // SAFETY: JS buferni `nur_alloc(len)` orqali oldi va egalikni bizga qaytardi.
        unsafe { take_string(ptr, len) }
    }
    fn history_listen(&self, callback: u32) {
        unsafe { ffi::history_listen(callback) }
    }
    fn set_title(&self, title: &str) {
        unsafe { ffi::set_title(title.as_ptr(), title.len()) }
    }
    fn save_file(&self, name: &str, mime: &str, content: &str) {
        unsafe {
            ffi::save_file(
                name.as_ptr(),
                name.len(),
                mime.as_ptr(),
                mime.len(),
                content.as_ptr(),
                content.len(),
            )
        }
    }
    fn today(&self) -> String {
        let mut len = 0usize;
        let ptr = unsafe { ffi::today(&mut len) };
        // SAFETY: `location` bilan bir xil — bufer `nur_alloc` dan.
        unsafe { take_string(ptr, len) }
    }
}

/// JS → Rust satr uzatish uchun bufer ajratadi. Egalik JS'ga o'tadi va
/// u buferni `nur_dispatch` yoki `storage_get` orqali qaytaradi.
#[unsafe(no_mangle)]
pub extern "C" fn nur_alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()).cast::<u8>()
}

/// # Safety
/// `ptr`/`len` aynan `nur_alloc(len)` qaytargan bufer bo'lishi va faqat bir marta berilishi shart.
unsafe fn take_string(ptr: *mut u8, len: usize) -> String {
    let bytes = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) };
    String::from_utf8(bytes.into_vec())
        .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// JS voqeani shu yerga yuboradi.
///
/// # Safety
/// Satr buferlari `nur_alloc` orqali olingan bo'lishi shart (ko'prik shunday qiladi).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nur_dispatch(
    callback: u32,
    value_ptr: *mut u8,
    value_len: usize,
    key_ptr: *mut u8,
    key_len: usize,
    flags: u32,
) {
    let event = Event {
        value: unsafe { take_string(value_ptr, value_len) },
        key: unsafe { take_string(key_ptr, key_len) },
        checked: flags & 1 != 0,
        claimed: flags & 2 != 0,
    };
    events::dispatch(callback, &event);
}

/// Brauzerda ilovani ishga tushiradi (odatda [`crate::start!`] orqali).
pub fn start<V: Widget>(selector: &str, theme: &Theme, app: impl FnOnce() -> V) {
    std::panic::set_hook(Box::new(|info| {
        WebBackend.log(LogLevel::Error, &format!("nur panic: {info}"));
    }));
    backend::install(Rc::new(WebBackend));
    crate::mount_with_theme(selector, theme, app);
}
