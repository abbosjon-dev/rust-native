//! # Oyna tizimi: X11 va Wayland uchun umumiy ish sikli
//!
//! Har bir oyna tizimi [`Window`] traitini bajaradi: voqealarni o'qiydi, tayyor
//! kadrni ekranga chiqaradi va tizim buferi bilan ishlaydi. Qolgani —
//! [`event_loop`] — ikkalasi uchun bitta.

use std::io;
use std::time::{Duration, Instant};

use nur::backend::Backend;

use crate::NativeBackend;
use crate::font::Fonts;
use crate::raster::Canvas;
use crate::style::Cursor;

/// Oyna tizimidan kelgan voqea (koordinatalar — fizik piksellarda).
#[derive(Debug, Clone, PartialEq)]
pub enum WinEvent {
    /// Oyna mazmunini qayta chizish kerak (X11 `Expose`).
    Expose,
    Resize(u32, u32),
    Motion(f32, f32),
    Down(f32, f32),
    Up(f32, f32),
    /// O'rta tugma (PRIMARY'ni qo'yish).
    Middle(f32, f32),
    /// O'ng tugma (kontekst menyusi).
    Context(f32, f32),
    /// Sichqonchaning yon tugmalari: orqaga (`false`) / oldinga (`true`).
    Nav(bool),
    /// Aylantirish: joy va siljish (CSS piksellarda, pastga — musbat).
    Wheel(f32, f32, f32),
    /// Gorizontal aylantirish (touchpad, g'ildirak yon tomonga): o'ngga — musbat.
    WheelX(f32, f32, f32),
    /// Touchpad barmoq bilan: joy va aniq siljish (dx, dy), silliqlashsiz.
    Pan(f32, f32, f32, f32),
    /// Barmoqlar uzildi: vertikal tezlik (px/ms) — inersiya.
    Fling(f32, f32, f32),
    Key {
        keysym: u32,
        shift: bool,
        ctrl: bool,
    },
    Leave,
    Close,
    /// Tizim buferidan olingan matn ([`Window::request_paste`] javobi).
    Paste(String),
    /// Ekran zichligi o'zgardi (Wayland: oyna boshqa ekranga o'tdi).
    Scale(f32),
    /// Ilova o'zgarmagan bo'lsa ham kadrni qayta chiqarish (masalan, sarlavha).
    Refresh,
}

/// To'rtburchak: x, y, kenglik, balandlik.
pub type Region = (usize, usize, usize, usize);

pub trait Window {
    /// Voqealarni o'qiydi; `timeout` ichida hech narsa kelmasa — bo'sh ro'yxat.
    fn poll(&mut self, timeout: Duration) -> io::Result<Vec<WinEvent>>;
    /// Yangi kadr chiqarish mumkinmi (Wayland: oldingi kadr ko'rsatilganmi).
    fn ready(&self) -> bool {
        true
    }
    /// Kadrning `region` qismi o'zgargan. `false` — hozir chiqarib bo'lmadi
    /// (bo'sh bufer yo'q), keyinroq yana urinish kerak.
    fn present(&mut self, canvas: &Canvas, region: Region) -> io::Result<bool>;
    /// Belgilangan matn (PRIMARY: o'rta tugma bilan qo'yiladi).
    fn set_primary(&mut self, _text: String) -> io::Result<()> {
        Ok(())
    }
    /// PRIMARY matni: bizda bo'lsa — darhol, aks holda keyinroq [`WinEvent::Paste`].
    fn request_primary(&mut self) -> io::Result<Option<String>> {
        Ok(None)
    }
    /// Matnni tizim buferiga qo'yadi.
    fn set_clipboard(&mut self, text: String) -> io::Result<()>;
    /// Bufer bizda bo'lsa — matni darhol; aks holda javob keyinroq
    /// [`WinEvent::Paste`] bo'lib keladi.
    fn request_paste(&mut self) -> io::Result<Option<String>>;
    /// Oyna sarlavhasi.
    fn set_title(&mut self, _title: &str) -> io::Result<()> {
        Ok(())
    }
    /// To'liq ekran rejimini almashtiradi (F11).
    fn toggle_fullscreen(&mut self) -> io::Result<()> {
        Ok(())
    }
    /// Oynani kattalashtirish so'rovi (oldingi safar kattalashtirilgan holda yopilgan bo'lsa).
    fn set_maximized(&mut self) -> io::Result<()> {
        Ok(())
    }
    /// Oyna hozir kattalashtirilgan (yoki to'liq ekran)mi.
    fn maximized(&mut self) -> bool {
        false
    }
    /// Kattalashtirishdan oldingi kontent o'lchami (fizik px), ma'lum bo'lsa.
    fn floating_size(&self) -> Option<(u32, u32)> {
        None
    }

    /// Oxirgi sichqoncha bosilishida Shift bosilganmi (belgilashni kengaytirish).
    fn shift_held(&self) -> bool {
        false
    }

    /// Oxirgi sichqoncha tugmasi/g'ildiragida Ctrl bosilganmi (Ctrl+g'ildirak — masshtab).
    fn ctrl_held(&self) -> bool {
        false
    }

    fn set_cursor(&mut self, _cursor: Cursor) -> io::Result<()> {
        Ok(())
    }
}

/// Ikki sohani o'z ichiga olgan eng kichik to'rtburchak (bo'sh soha hisobga olinmaydi).
fn union(a: Option<Region>, b: Region) -> Region {
    match a {
        None => b,
        Some(a) if a.2 == 0 || a.3 == 0 => b,
        Some(a) if b.2 == 0 || b.3 == 0 => a,
        Some((x, y, w, h)) => {
            let (x0, y0) = (x.min(b.0), y.min(b.1));
            let (x1, y1) = ((x + w).max(b.0 + b.2), (y + h).max(b.1 + b.3));
            (x0, y0, x1 - x0, y1 - y0)
        }
    }
}

/// Brauzerdagi masshtab bosqichlari (Ctrl+= / Ctrl+-).
const ZOOMS: [f32; 13] = [
    0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0,
];

/// Joriy masshtabdan `dir` bosqich (0 — asl holiga).
fn zoom_step(zoom: f32, dir: i32) -> f32 {
    let i = ZOOMS
        .iter()
        .position(|z| (z - zoom).abs() < 0.001)
        .unwrap_or(5) as i32;
    match dir {
        0 => 1.0,
        d => ZOOMS[(i + d).clamp(0, ZOOMS.len() as i32 - 1) as usize],
    }
}

/// Ctrl bilan bosilgan masshtab tugmasi: +1, -1 yoki 0 (asl holi).
fn zoom_key(keysym: u32) -> Option<i32> {
    match keysym {
        0x3d | 0x2b | 0xffab => Some(1),  // = + KP_Add
        0x2d | 0x5f | 0xffad => Some(-1), // - _ KP_Subtract
        0x30 | 0xffb0 => Some(0),         // 0 KP_0
        _ => None,
    }
}

const ZOOM_KEY: &str = "nur-zoom";
pub(crate) const WINDOW_KEY: &str = "nur-window";

/// Masshtabni `to` ga o'zgartiradi: ko'rinish sohasi CSS px da qayta hisoblanadi,
/// tanlov saqlanadi. Yangi `k` (o'zgarmasa — `None`).
fn rezoom(
    backend: &NativeBackend,
    base: f32,
    zoom: &mut f32,
    size: Option<(u32, u32)>,
    to: f32,
) -> Option<f32> {
    if (to - *zoom).abs() < 0.001 {
        return None;
    }
    // Oyna o'lchami (px): oxirgi Resize'dan, bo'lmasa joriy ko'rinishdan.
    let (vw, vh) = backend.viewport();
    let old = base * *zoom;
    let (w, h) = size.map_or((vw * old, vh * old), |(w, h)| (w as f32, h as f32));
    *zoom = to;
    let k = base * to;
    backend.set_scale(k);
    backend.set_viewport(w / k, h / k);
    Backend::storage_set(backend, ZOOM_KEY, &to.to_string());
    Some(k)
}

/// F11 keysym'i: to'liq ekran.
const F11: u32 = 0xffc8;

/// Keysym → `NativeBackend::key` chaqiruvi. `dead` — kutilayotgan o'lik tugma
/// (´, ¨, ^ ...): keyingi harf bilan birlashtiriladi (´ + e → é).
fn key(backend: &NativeBackend, dead: &mut Option<u32>, keysym: u32, shift: bool, ctrl: bool) {
    if !ctrl && crate::x11::is_dead(keysym) {
        if let Some(prev) = dead.take() {
            // Oldingisi urg'u bo'lib yoziladi; ikki marta bosilgani shu bilan tugaydi.
            backend.type_text(&crate::x11::compose(prev, None));
            if prev == keysym {
                return;
            }
        }
        *dead = Some(keysym);
        return;
    }
    if let Some(prev) = *dead {
        let c = crate::x11::keysym_char(keysym);
        let name = crate::x11::key_name(keysym);
        if c.is_none() && name.is_none() {
            // Shift kabi modifikator — kutish davom etadi.
            return;
        }
        *dead = None;
        if !ctrl && let Some(c) = c {
            backend.type_text(&crate::x11::compose(prev, Some(c)));
            return;
        }
        if name != Some("Escape") {
            backend.type_text(&crate::x11::compose(prev, None));
        }
    }
    if let Some(name) = crate::x11::key_name(keysym) {
        let text = (name == " ").then_some(' ');
        backend.key(name, text, shift, ctrl);
    } else if let Some(c) = crate::x11::keysym_char(keysym) {
        backend.key(&c.to_string(), Some(c), shift, ctrl);
    }
}

/// Asosiy sikl: voqealar → backend → kadr → oyna.
pub fn event_loop(win: &mut dyn Window, backend: &NativeBackend, fonts: &Fonts) -> io::Result<()> {
    // Ilova masshtabi (`NUR_SCALE`) × ekran zichligi (Wayland xabar qiladi).
    let base = backend.scale();
    // Ekran zichligi (kompozitor) va foydalanuvchi masshtabi (Ctrl+= / Ctrl+-).
    let mut density = 1.0;
    let mut zoom = Backend::storage_get(backend, ZOOM_KEY)
        .and_then(|z| z.parse::<f32>().ok())
        .filter(|z| ZOOMS.iter().any(|x| (x - z).abs() < 0.001))
        .unwrap_or(1.0);
    let mut k = base * zoom;
    if zoom != 1.0 {
        backend.set_scale(k);
    }

    let mut dead: Option<u32> = None;
    let start = Instant::now();
    let mut frame: Option<Canvas> = None;
    let mut frame_at = Instant::now();
    // Chiqarilmay qolgan o'zgarishlar (oyna tayyor bo'lmagan payt).
    let mut unsent: Option<Region> = None;
    let debug = std::env::var("NUR_DEBUG").is_ok();
    let mut size = None;
    // `Auto` — birinchi aylanishda strelka albatta o'rnatiladi.
    let mut cursor = Cursor::Auto;
    let mut primary: Option<String> = None;
    backend.set_system_clipboard(true);
    let mut before_max: Option<(u32, u32)> = None;
    if Backend::storage_get(backend, WINDOW_KEY).is_some_and(|s| s.ends_with(" max")) {
        win.set_maximized()?;
    }
    loop {
        let wait = backend
            .next_timer()
            .map_or(Duration::from_millis(500), |ms| {
                Duration::from_millis(ms.clamp(1, 500))
            });
        let busy = backend.is_dirty() || unsent.is_some();
        let events = win.poll(if busy && win.ready() {
            Duration::from_millis(1)
        } else if backend.is_animating() || busy {
            // ~60 kadr/s: oldingi kadrdan beri o'tgan vaqtni hisobga olamiz.
            let since = frame_at.elapsed();
            Duration::from_millis(16)
                .saturating_sub(since)
                .max(Duration::from_millis(1))
        } else {
            wait
        })?;
        // Hodisalar joriy vaqt bilan ishlansin (masalan, yorliq hisobi).
        backend.run_timers(start.elapsed().as_millis() as u64);
        let mut expose = false;
        for e in events {
            if debug {
                eprintln!("[{} ms] {e:?}", start.elapsed().as_millis());
            }
            match e {
                WinEvent::Close => {
                    // Oyna o'lchami (masshtabsiz CSS px) keyingi ishga tushirish uchun.
                    // Kattalashtirilgan bo'lsa — oddiy holatdagi o'lcham va belgi.
                    let (vw, vh) = backend.viewport();
                    let max = win.maximized();
                    let (vw, vh) = match (max, win.floating_size().or(before_max)) {
                        (true, Some((w, h))) => (w as f32 / k, h as f32 / k),
                        _ => (vw, vh),
                    };
                    let saved = format!(
                        "{} {}{}",
                        (vw * zoom).round(),
                        (vh * zoom).round(),
                        if max { " max" } else { "" }
                    );
                    Backend::storage_set(backend, WINDOW_KEY, &saved);
                    return Ok(());
                }
                WinEvent::Expose => expose = true,
                // X11 oyna surilganda ham ConfigureNotify yuboradi.
                WinEvent::Resize(w, h) if size != Some((w, h)) => {
                    // Oldingi o'lcham: X11'da kattalashtirishdan oldingisini bilish uchun.
                    before_max = size;
                    size = Some((w, h));
                    backend.set_viewport(w as f32 / k, h as f32 / k);
                }
                WinEvent::Resize(..) => {}
                WinEvent::Motion(x, y) => backend.pointer_move(x / k, y / k),
                WinEvent::Down(x, y) => {
                    backend.set_shift(win.shift_held());
                    backend.pointer_down(x / k, y / k);
                    backend.set_shift(false);
                }
                WinEvent::Up(x, y) => backend.pointer_up(x / k, y / k),
                WinEvent::Middle(x, y) => {
                    if backend.middle_click(x / k, y / k)
                        && let Some(text) = win.request_primary()?
                    {
                        backend.paste_text(&text);
                    }
                }
                WinEvent::Nav(forward) => backend.history_go(if forward { 1 } else { -1 }),
                WinEvent::Context(x, y) => {
                    backend.context_menu(x / k, y / k);
                }
                WinEvent::Wheel(_, _, dy) if win.ctrl_held() => {
                    let to = zoom_step(zoom, if dy < 0.0 { 1 } else { -1 });
                    k = rezoom(backend, base * density, &mut zoom, size, to).unwrap_or(k);
                }
                // Shift + g'ildirak — gorizontal.
                WinEvent::Wheel(x, y, d) if win.shift_held() => backend.wheel_x(x / k, y / k, d),
                WinEvent::Wheel(x, y, dy) => backend.wheel(x / k, y / k, dy),
                WinEvent::WheelX(x, y, dx) => backend.wheel_x(x / k, y / k, dx),
                WinEvent::Pan(x, y, dx, dy) => backend.pan(x / k, y / k, dx, dy),
                WinEvent::Fling(x, y, vy) => backend.fling(x / k, y / k, vy),
                WinEvent::Leave => backend.pointer_leave(),
                WinEvent::Key {
                    keysym, ctrl: true, ..
                } if zoom_key(keysym).is_some() => {
                    let to = zoom_step(zoom, zoom_key(keysym).unwrap_or(0));
                    k = rezoom(backend, base * density, &mut zoom, size, to).unwrap_or(k);
                }
                WinEvent::Key { keysym: F11, .. } => win.toggle_fullscreen()?,
                WinEvent::Key {
                    keysym,
                    shift,
                    ctrl,
                } => key(backend, &mut dead, keysym, shift, ctrl),
                WinEvent::Paste(text) => backend.paste_text(&text),
                WinEvent::Scale(s) => {
                    density = s;
                    k = base * s * zoom;
                    backend.set_scale(k);
                    size = None;
                }
                WinEvent::Refresh => {
                    unsent.get_or_insert((0, 0, 0, 0));
                }
            }
        }
        if backend.cursor() != cursor {
            cursor = backend.cursor();
            win.set_cursor(cursor)?;
        }
        if let Some(title) = backend.take_title() {
            win.set_title(&title)?;
        }
        // Belgilangan matn PRIMARY bo'ladi (faqat o'zgarganda).
        if let Some(text) = backend.primary_text()
            && primary.as_ref() != Some(&text)
        {
            primary = Some(text.clone());
            win.set_primary(text)?;
        }
        // `<a href="https://…">` — tizim brauzerida.
        for url in backend.take_open_urls() {
            open_external(&url);
        }
        // Nusxalash/qo'yish: tizim buferi.
        if let Some(text) = backend.take_copied() {
            win.set_clipboard(text)?;
        }
        if backend.take_paste_request()
            && let Some(text) = win.request_paste()?
        {
            backend.paste_text(&text);
        }
        backend.run_timers(start.elapsed().as_millis() as u64);
        if !win.ready() {
            continue;
        }
        if backend.is_dirty() || backend.is_animating() || frame.is_none() {
            frame_at = Instant::now();
            let next = backend.render(fonts);
            // Faqat o'zgargan to'rtburchak yuboriladi (sichqoncha harakati,
            // kursor, kichik animatsiyalar — bir necha kilobayt).
            let damage = match &frame {
                Some(prev) => next.diff(prev),
                None => Some((0, 0, next.w, next.h)),
            };
            if let Some(d) = damage {
                unsent = Some(union(unsent, d));
            }
            frame = Some(next);
        }
        if let Some(c) = &frame {
            if expose {
                unsent = Some((0, 0, c.w, c.h));
            }
            if let Some(r) = unsent {
                if debug {
                    eprintln!("[{} ms] kadr {:?}", start.elapsed().as_millis(), r);
                }
                if win.present(c, r)? {
                    unsent = None;
                }
            }
        }
    }
}

impl Window for crate::x11::Conn {
    fn poll(&mut self, timeout: Duration) -> io::Result<Vec<WinEvent>> {
        use crate::x11::XEvent;
        // Aniqlangan zichlik (Xft.dpi) — birinchi voqea bo'lib.
        let first = self.density.take().map(WinEvent::Scale);
        Ok(first
            .into_iter()
            .chain(
                crate::x11::Conn::poll(self, timeout)?
                    .into_iter()
                    .filter_map(|e| {
                        Some(match e {
                            XEvent::Expose => WinEvent::Expose,
                            XEvent::Resize(w, h) => WinEvent::Resize(u32::from(w), u32::from(h)),
                            XEvent::Motion(x, y) => WinEvent::Motion(f32::from(x), f32::from(y)),
                            XEvent::Press(1, x, y) => WinEvent::Down(f32::from(x), f32::from(y)),
                            XEvent::Press(4, x, y) => {
                                WinEvent::Wheel(f32::from(x), f32::from(y), -60.0)
                            }
                            XEvent::Press(5, x, y) => {
                                WinEvent::Wheel(f32::from(x), f32::from(y), 60.0)
                            }
                            XEvent::Press(6, x, y) => {
                                WinEvent::WheelX(f32::from(x), f32::from(y), -60.0)
                            }
                            XEvent::Press(7, x, y) => {
                                WinEvent::WheelX(f32::from(x), f32::from(y), 60.0)
                            }
                            XEvent::Release(1, x, y) => WinEvent::Up(f32::from(x), f32::from(y)),
                            XEvent::Press(2, x, y) => WinEvent::Middle(f32::from(x), f32::from(y)),
                            XEvent::Press(3, x, y) => WinEvent::Context(f32::from(x), f32::from(y)),
                            XEvent::Press(8, ..) => WinEvent::Nav(false),
                            XEvent::Press(9, ..) => WinEvent::Nav(true),
                            XEvent::Press(..) | XEvent::Release(..) => return None,
                            XEvent::Key { keysym, state } => WinEvent::Key {
                                keysym,
                                shift: state & 1 != 0,
                                ctrl: state & 4 != 0,
                            },
                            XEvent::Leave => WinEvent::Leave,
                            XEvent::Close => WinEvent::Close,
                            XEvent::Paste(text) => WinEvent::Paste(text),
                        })
                    }),
            )
            .collect())
    }

    fn present(&mut self, canvas: &Canvas, region: Region) -> io::Result<bool> {
        self.put_region(canvas.w, &canvas.px, region)?;
        Ok(true)
    }

    fn set_clipboard(&mut self, text: String) -> io::Result<()> {
        crate::x11::Conn::set_clipboard(self, text)
    }

    fn request_paste(&mut self) -> io::Result<Option<String>> {
        crate::x11::Conn::request_paste(self)
    }

    fn set_primary(&mut self, text: String) -> io::Result<()> {
        crate::x11::Conn::set_primary(self, text)
    }

    fn request_primary(&mut self) -> io::Result<Option<String>> {
        crate::x11::Conn::request_primary(self)
    }

    fn set_cursor(&mut self, cursor: Cursor) -> io::Result<()> {
        crate::x11::Conn::set_cursor(self, cursor)
    }

    fn set_title(&mut self, title: &str) -> io::Result<()> {
        crate::x11::Conn::set_title(self, title)
    }

    fn toggle_fullscreen(&mut self) -> io::Result<()> {
        crate::x11::Conn::toggle_fullscreen(self)
    }

    fn set_maximized(&mut self) -> io::Result<()> {
        crate::x11::Conn::set_maximized(self)
    }

    fn maximized(&mut self) -> bool {
        crate::x11::Conn::maximized(self).unwrap_or(false)
    }

    fn shift_held(&self) -> bool {
        self.button_state & 1 != 0
    }

    fn ctrl_held(&self) -> bool {
        self.button_state & 4 != 0
    }
}

/// Tashqi havolani tizimdagi dastur bilan ochadi (`xdg-open`; macOS'da `open`).
fn open_external(url: &str) {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let spawned = std::process::Command::new(opener)
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    match spawned {
        // Tugashini kutamiz (zombi jarayon qolmasin), lekin asosiy oqimni to'xtatmay.
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
        }
        Err(e) => eprintln!("nur: {url} ochilmadi ({opener}: {e})"),
    }
}

#[cfg(test)]
mod zoom_tests {
    use super::*;

    #[test]
    fn zoom_levels() {
        assert_eq!(zoom_step(1.0, 1), 1.1);
        assert_eq!(zoom_step(1.0, -1), 0.9);
        assert_eq!(zoom_step(3.0, 1), 3.0, "eng katta");
        assert_eq!(zoom_step(0.5, -1), 0.5, "eng kichik");
        assert_eq!(zoom_step(2.5, 0), 1.0);
        assert_eq!(zoom_key(0x3d), Some(1));
        assert_eq!(zoom_key(0xffad), Some(-1));
        assert_eq!(zoom_key(0x30), Some(0));
        assert_eq!(zoom_key(0x61), None);
    }
}
