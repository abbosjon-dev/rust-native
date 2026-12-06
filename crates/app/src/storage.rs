//! Platformaga qarab holatni saqlash:
//! - Web (WASM): brauzer `localStorage`
//! - Desktop / Android / iOS: ilova ma'lumotlar papkasidagi JSON fayl
//!
//! Xatolar hech qachon ilovani yiqitmaydi — eng yomon holda bo'sh ro'yxat qaytadi.

use vazifa_core::TaskList;

const KEY: &str = "vazifa.tasks.v1";

pub fn load() -> TaskList {
    read_raw()
        .and_then(|s| TaskList::from_json(&s).ok())
        .unwrap_or_default()
}

pub fn save(list: &TaskList) {
    write_raw(&list.to_json());
}

#[cfg(target_arch = "wasm32")]
fn local_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

#[cfg(target_arch = "wasm32")]
fn read_raw() -> Option<String> {
    local_storage()?.get_item(KEY).ok()?
}

#[cfg(target_arch = "wasm32")]
fn write_raw(data: &str) {
    if let Some(s) = local_storage() {
        let _ = s.set_item(KEY, data);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn file_path() -> Option<std::path::PathBuf> {
    // Android/iOS'da `dirs` ba'zan None qaytaradi — unda joriy (sandbox) papkadan foydalanamiz.
    let base = dirs::data_dir()
        .or_else(|| std::env::current_dir().ok())?
        .join("vazifa");
    std::fs::create_dir_all(&base).ok()?;
    Some(base.join(format!("{KEY}.json")))
}

#[cfg(not(target_arch = "wasm32"))]
fn read_raw() -> Option<String> {
    std::fs::read_to_string(file_path()?).ok()
}

#[cfg(not(target_arch = "wasm32"))]
fn write_raw(data: &str) {
    let Some(path) = file_path() else { return };
    // Atomik yozish: avval vaqtinchalik faylga, keyin rename — elektr o'chsa ham fayl buzilmaydi.
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, data).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}
