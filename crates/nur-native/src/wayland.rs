//! # Wayland: libwayland'siz, to'g'ridan-to'g'ri protokol bilan oyna
//!
//! Kompozitor bilan `$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY` soketi orqali gaplashamiz.
//! Faqat kerakli interfeyslar:
//!
//! - `wl_compositor`, `wl_shm` (umumiy xotira: `XDG_RUNTIME_DIR`dagi o'chirilgan
//!   fayl, kompozitorga fayl deskriptori `SCM_RIGHTS` bilan beriladi),
//!   ikki bufer (XRGB8888), `frame` qayta chaqiruvi bilan kadr tezligi;
//! - `xdg_wm_base` / `xdg_surface` / `xdg_toplevel` (o'lcham, yopish), mavjud bo'lsa
//!   `zxdg_decoration_manager_v1` (oyna ramkasini kompozitor chizadi);
//! - `wl_seat`: sichqoncha (o'z kursorimiz bilan) va klaviatura — kompozitor
//!   yuborgan XKB xaritasini o'zimiz o'qiymiz (tugma kodlari, belgilar, guruhlar,
//!   Shift/CapsLock/Ctrl/AltGr), tugmani bosib turish takrorlanadi;
//! - `wl_data_device_manager`: nusxalash/qo'yish (tizim buferi);
//!   `zwp_primary_selection_device_manager_v1`: belgilangan matn (o'rta tugma).
//!
//! libc'dan faqat `sendmsg`/`recvmsg` (deskriptor uzatish) va `pipe2`.

use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::fs::FileExt;
use std::os::unix::net::UnixStream;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::deco::{self, Part, TitleBar};
use crate::raster::Canvas;
use crate::style::Cursor;
use crate::window::{Region, WinEvent, Window};

// --- libc ---------------------------------------------------------------

#[repr(C)]
struct IoVec {
    base: *mut u8,
    len: usize,
}

#[repr(C)]
struct MsgHdr {
    name: *mut u8,
    namelen: u32,
    iov: *mut IoVec,
    iovlen: usize,
    control: *mut u8,
    controllen: usize,
    flags: i32,
}

unsafe extern "C" {
    fn sendmsg(fd: i32, msg: *const MsgHdr, flags: i32) -> isize;
    fn recvmsg(fd: i32, msg: *mut MsgHdr, flags: i32) -> isize;
    fn pipe2(fds: *mut i32, flags: i32) -> i32;
}

const SOL_SOCKET: i32 = 1;
const SCM_RIGHTS: i32 = 1;
const MSG_NOSIGNAL: i32 = 0x4000;
const MSG_CMSG_CLOEXEC: i32 = 0x4000_0000;
const O_CLOEXEC: i32 = 0o2_000_000;
/// `cmsghdr` sarlavhasi (64-bitli Linux): uzunlik (usize), daraja, tur.
const CMSG_HDR: usize = 16;

fn align8(n: usize) -> usize {
    (n + 7) & !7
}

/// Ma'lumot va fayl deskriptorlarini bitta xabarda yuboradi.
fn send_with_fds(sock: &UnixStream, data: &[u8], fds: &[RawFd]) -> io::Result<usize> {
    let mut iov = IoVec {
        base: data.as_ptr() as *mut u8,
        len: data.len(),
    };
    let mut control = [0u64; 8];
    let space = CMSG_HDR + align8(4 * fds.len());
    if space > std::mem::size_of_val(&control) {
        return Err(io::Error::other("juda ko'p deskriptor"));
    }
    {
        // SAFETY: `control` 64 bayt, 8 ga tekislangan; faqat uning ichiga yozamiz.
        let bytes =
            unsafe { std::slice::from_raw_parts_mut(control.as_mut_ptr().cast::<u8>(), space) };
        bytes[..8].copy_from_slice(&(CMSG_HDR + 4 * fds.len()).to_ne_bytes());
        bytes[8..12].copy_from_slice(&SOL_SOCKET.to_ne_bytes());
        bytes[12..16].copy_from_slice(&SCM_RIGHTS.to_ne_bytes());
        for (i, fd) in fds.iter().enumerate() {
            bytes[16 + i * 4..20 + i * 4].copy_from_slice(&fd.to_ne_bytes());
        }
    }
    let msg = MsgHdr {
        name: std::ptr::null_mut(),
        namelen: 0,
        iov: &mut iov,
        iovlen: 1,
        control: if fds.is_empty() {
            std::ptr::null_mut()
        } else {
            control.as_mut_ptr().cast()
        },
        controllen: if fds.is_empty() { 0 } else { space },
        flags: 0,
    };
    loop {
        // SAFETY: barcha ko'rsatkichlar shu funksiya davomida yashaydigan buferlarga.
        let n = unsafe { sendmsg(sock.as_raw_fd(), &msg, MSG_NOSIGNAL) };
        if n >= 0 {
            return Ok(n as usize);
        }
        let e = io::Error::last_os_error();
        // Signal uzib qo'ygan bo'lsa — qaytadan.
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

/// O'qiydi; kelgan deskriptorlar `fds` ga qo'shiladi.
fn recv_with_fds(
    sock: &UnixStream,
    buf: &mut [u8],
    fds: &mut VecDeque<OwnedFd>,
) -> io::Result<usize> {
    let mut iov = IoVec {
        base: buf.as_mut_ptr(),
        len: buf.len(),
    };
    let mut control = [0u64; 32];
    let mut msg = MsgHdr {
        name: std::ptr::null_mut(),
        namelen: 0,
        iov: &mut iov,
        iovlen: 1,
        control: control.as_mut_ptr().cast(),
        controllen: std::mem::size_of_val(&control),
        flags: 0,
    };
    let n = loop {
        // SAFETY: yuqoridagidek; yadro `controllen` ni haqiqiy uzunlikka o'rnatadi.
        let n = unsafe { recvmsg(sock.as_raw_fd(), &mut msg, MSG_CMSG_CLOEXEC) };
        if n >= 0 {
            break n;
        }
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    };
    // SAFETY: `controllen` bayt yadro tomonidan to'ldirilgan.
    let bytes =
        unsafe { std::slice::from_raw_parts(control.as_ptr().cast::<u8>(), msg.controllen) };
    let mut at = 0;
    while at + CMSG_HDR <= bytes.len() {
        let len = usize::from_ne_bytes(bytes[at..at + 8].try_into().unwrap_or_default());
        let level = i32::from_ne_bytes(bytes[at + 8..at + 12].try_into().unwrap_or_default());
        let ty = i32::from_ne_bytes(bytes[at + 12..at + 16].try_into().unwrap_or_default());
        if len < CMSG_HDR || at + len > bytes.len() {
            break;
        }
        if level == SOL_SOCKET && ty == SCM_RIGHTS {
            for c in bytes[at + CMSG_HDR..at + len].chunks_exact(4) {
                let fd = i32::from_ne_bytes([c[0], c[1], c[2], c[3]]);
                // SAFETY: yadro bizga yangi, ochiq deskriptor berdi.
                fds.push_back(unsafe { OwnedFd::from_raw_fd(fd) });
            }
        }
        at += align8(len);
    }
    if n == 0 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "kompozitor ulanishni yopdi",
        ));
    }
    Ok(n as usize)
}

fn pipe() -> io::Result<(File, File)> {
    let mut fds = [0i32; 2];
    // SAFETY: `fds` — ikki elementli massiv.
    if unsafe { pipe2(fds.as_mut_ptr(), O_CLOEXEC) } < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: yangi ochilgan deskriptorlar, egasi endi biz.
    Ok(unsafe { (File::from_raw_fd(fds[0]), File::from_raw_fd(fds[1])) })
}

// --- Xabar yozish va o'qish -----------------------------------------------

struct Msg {
    buf: Vec<u8>,
    fds: Vec<RawFd>,
}

impl Msg {
    fn new(object: u32, opcode: u16) -> Self {
        let mut buf = Vec::with_capacity(32);
        buf.extend_from_slice(&object.to_ne_bytes());
        buf.extend_from_slice(&u32::from(opcode).to_ne_bytes());
        Msg {
            buf,
            fds: Vec::new(),
        }
    }

    fn u(mut self, v: u32) -> Self {
        self.buf.extend_from_slice(&v.to_ne_bytes());
        self
    }

    fn i(mut self, v: i32) -> Self {
        self.buf.extend_from_slice(&v.to_ne_bytes());
        self
    }

    fn s(mut self, v: &str) -> Self {
        self.buf
            .extend_from_slice(&(v.len() as u32 + 1).to_ne_bytes());
        self.buf.extend_from_slice(v.as_bytes());
        self.buf.push(0);
        while self.buf.len() % 4 != 0 {
            self.buf.push(0);
        }
        self
    }

    fn fd(mut self, fd: RawFd) -> Self {
        self.fds.push(fd);
        self
    }
}

/// Voqea argumentlarini ketma-ket o'qish.
struct Args<'a> {
    d: &'a [u8],
    at: usize,
}

impl Args<'_> {
    fn u(&mut self) -> u32 {
        let v = self
            .d
            .get(self.at..self.at + 4)
            .map_or(0, |b| u32::from_ne_bytes([b[0], b[1], b[2], b[3]]));
        self.at += 4;
        v
    }

    fn i(&mut self) -> i32 {
        self.u() as i32
    }

    /// `wl_fixed`: 24.8 qo'zg'almas nuqtali son.
    fn f(&mut self) -> f32 {
        self.i() as f32 / 256.0
    }

    fn arr(&mut self) -> &[u8] {
        let n = self.u() as usize;
        let start = self.at.min(self.d.len());
        let end = (start + n).min(self.d.len());
        self.at += (n + 3) & !3;
        &self.d[start..end]
    }

    fn s(&mut self) -> String {
        let b = self.arr();
        String::from_utf8_lossy(b.strip_suffix(&[0]).unwrap_or(b)).into_owned()
    }
}

// --- Obyektlar --------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
enum Obj {
    Display,
    Registry,
    SyncDone,
    FrameDone,
    Compositor,
    Shm,
    Pool,
    Buffer,
    Surface,
    WmBase,
    XdgSurface,
    Toplevel,
    Seat,
    Pointer,
    Keyboard,
    DeviceManager,
    DataDevice,
    Source,
    Offer,
    PrimaryManager,
    PrimaryDevice,
    PrimarySource,
    PrimaryOffer,
    DecorationManager,
    Decoration,
    Output,
    Viewporter,
    Viewport,
    FractionalManager,
    Fractional,
    CursorShapeManager,
    CursorShapeDevice,
}

struct Buf {
    id: u32,
    busy: bool,
    offset: u64,
    /// Shu buferga oxirgi yozilgandan beri o'zgargan qism (`None` — hech narsa).
    stale: Option<Region>,
    /// Sarlavha qatori qayta yozilishi kerak.
    bar_stale: bool,
}

/// Matn uchun MIME turlari (afzalroqlari oldin).
const TEXT_MIMES: [&str; 4] = [
    "text/plain;charset=utf-8",
    "UTF8_STRING",
    "text/plain",
    "STRING",
];

pub struct Wl {
    sock: UnixStream,
    rbuf: Vec<u8>,
    fds: VecDeque<OwnedFd>,
    next_id: u32,
    objs: HashMap<u32, Obj>,
    globals: Vec<(u32, String, u32)>,
    compositor: u32,
    shm: u32,
    wm_base: u32,
    seat: u32,
    device_manager: u32,
    decoration_manager: u32,
    surface: u32,
    xdg_surface: u32,
    toplevel: u32,
    pointer: u32,
    keyboard: u32,
    data_device: u32,
    // Kadrlar.
    pool: u32,
    pool_file: Option<File>,
    bufs: Vec<Buf>,
    buf_size: (usize, usize),
    frame_pending: bool,
    synced: bool,
    configured: bool,
    pending_size: Option<(u32, u32)>,
    /// Oyna o'lchami (mantiqiy px, sarlavha bilan).
    size: (u32, u32),
    cursor_surface: u32,
    /// `wp_cursor_shape_v1`: kompozitor kursorlari (bo'lsa).
    shape_manager: u32,
    shape_device: u32,
    /// Sichqoncha oynaga kirgandagi tartib raqami (`set_cursor` uchun).
    enter_serial: u32,
    app_cursor: Cursor,
    shown_cursor: Option<Cursor>,
    cursor_cache: HashMap<(Cursor, usize), (u32, i32, i32)>,
    compositor_version: u32,
    /// Bufer masshtabi (HiDPI): kompozitor tavsiyasi yoki ekran masshtabi.
    /// Kasrli (1.25, 1.5) — faqat `wp_fractional_scale_v1` + `wp_viewporter` bilan.
    scale: f32,
    applied_scale: f32,
    preferred_scale: Option<u32>,
    /// `wp_fractional_scale_v1.preferred_scale` (÷120).
    fraction: Option<f32>,
    viewporter: u32,
    viewport: u32,
    fractional_manager: u32,
    /// Ko'rinish o'lchami (`wp_viewport.set_destination`, mantiqiy px).
    applied_dest: (u32, u32),
    outputs: HashMap<u32, u32>,
    entered: Vec<u32>,
    // O'z sarlavhamiz (kompozitor ramka chizmasa).
    csd: bool,
    bar: TitleBar,
    bar_cache: Option<Canvas>,
    /// Sichqoncha sarlavhadami; bosilgan sarlavha tugmasi; ilovada bosilganmi.
    in_bar: bool,
    bar_pressed: Option<Part>,
    content_pressed: bool,
    last_bar_click: Option<Instant>,
    /// Kattalashtirishdan oldingi o'lcham (qaytarishda kompozitor 0×0 yuborishi mumkin).
    floating: (u32, u32),
    /// To'liq ekran: o'z sarlavhamiz va chetlar yashiriladi.
    fullscreen: bool,
    /// wl_pointer.axis_source (0 — g'ildirak, 1 — barmoq, 2 — uzluksiz).
    axis_src: u32,
    /// Touchpad siljishlari (vaqt ms, dy) — inersiya tezligi uchun.
    pan_hist: Vec<(u32, f32)>,
    /// Keyingi configure'da o'lcham o'zgarmasa ham Resize yuboriladi.
    reflow: bool,
    // Kiritish.
    events: Vec<WinEvent>,
    pointer_at: (f32, f32),
    serial: u32,
    keymap: Option<Keymap>,
    mods: u32,
    locked: u32,
    group: u32,
    repeat: (i32, i32),
    held: Option<(u32, Instant)>,
    // Bufer.
    offers: HashMap<u32, Vec<String>>,
    selection: Option<u32>,
    source: u32,
    owned: Option<String>,
    paste_rx: Option<mpsc::Receiver<String>>,
    // PRIMARY (belgilangan matn, o'rta tugma).
    primary_manager: u32,
    primary_device: u32,
    primary_selection: Option<u32>,
    primary_source: u32,
    primary_owned: Option<String>,
}

impl Wl {
    pub fn connect(title: &str, w: u32, h: u32) -> io::Result<Wl> {
        let dir = std::env::var_os("XDG_RUNTIME_DIR")
            .ok_or_else(|| io::Error::other("XDG_RUNTIME_DIR o'rnatilmagan"))?;
        let name = std::env::var_os("WAYLAND_DISPLAY").unwrap_or_else(|| "wayland-0".into());
        let path = std::path::Path::new(&dir).join(name);
        let sock = UnixStream::connect(&path)?;
        let mut wl = Wl {
            sock,
            rbuf: Vec::new(),
            fds: VecDeque::new(),
            next_id: 2,
            objs: HashMap::from([(1, Obj::Display)]),
            globals: Vec::new(),
            compositor: 0,
            shm: 0,
            wm_base: 0,
            seat: 0,
            device_manager: 0,
            decoration_manager: 0,
            surface: 0,
            xdg_surface: 0,
            toplevel: 0,
            pointer: 0,
            keyboard: 0,
            data_device: 0,
            pool: 0,
            pool_file: None,
            bufs: Vec::new(),
            buf_size: (0, 0),
            frame_pending: false,
            synced: false,
            configured: false,
            pending_size: None,
            size: (w, h),
            cursor_surface: 0,
            shape_manager: 0,
            shape_device: 0,
            enter_serial: 0,
            app_cursor: Cursor::Default,
            shown_cursor: None,
            cursor_cache: HashMap::new(),
            compositor_version: 1,
            scale: 1.0,
            applied_scale: 1.0,
            preferred_scale: None,
            fraction: None,
            viewporter: 0,
            viewport: 0,
            fractional_manager: 0,
            applied_dest: (0, 0),
            outputs: HashMap::new(),
            entered: Vec::new(),
            csd: false,
            bar: TitleBar::new(title),
            bar_cache: None,
            in_bar: false,
            bar_pressed: None,
            content_pressed: false,
            last_bar_click: None,
            floating: (w, h),
            fullscreen: false,
            axis_src: 0,
            pan_hist: Vec::new(),
            reflow: false,
            events: Vec::new(),
            pointer_at: (0.0, 0.0),
            serial: 0,
            keymap: None,
            mods: 0,
            locked: 0,
            group: 0,
            repeat: (25, 600),
            held: None,
            offers: HashMap::new(),
            selection: None,
            source: 0,
            owned: None,
            paste_rx: None,
            primary_manager: 0,
            primary_device: 0,
            primary_selection: None,
            primary_source: 0,
            primary_owned: None,
        };
        let registry = wl.new_id(Obj::Registry);
        wl.send(Msg::new(1, 1).u(registry))?; // wl_display.get_registry
        wl.roundtrip()?;

        let globals = wl.globals.clone();
        for (name, iface, version) in globals {
            let (obj, max) = match iface.as_str() {
                "wl_compositor" => (Obj::Compositor, 6),
                "wl_shm" => (Obj::Shm, 1),
                "xdg_wm_base" => (Obj::WmBase, 2),
                "wl_seat" if wl.seat == 0 => (Obj::Seat, 5),
                "wl_data_device_manager" => (Obj::DeviceManager, 3),
                "zwp_primary_selection_device_manager_v1" => (Obj::PrimaryManager, 1),
                "zxdg_decoration_manager_v1" => (Obj::DecorationManager, 1),
                "wl_output" => (Obj::Output, 2),
                "wp_cursor_shape_manager_v1" => (Obj::CursorShapeManager, 1),
                "wp_viewporter" if std::env::var("NUR_NO_FRACTIONAL").is_err() => {
                    (Obj::Viewporter, 1)
                }
                "wp_fractional_scale_manager_v1" if std::env::var("NUR_NO_FRACTIONAL").is_err() => {
                    (Obj::FractionalManager, 1)
                }
                _ => continue,
            };
            let id = wl.new_id(obj);
            // wl_registry.bind: nom, interfeys, versiya, yangi id.
            wl.send(
                Msg::new(registry, 0)
                    .u(name)
                    .s(&iface)
                    .u(version.min(max))
                    .u(id),
            )?;
            match obj {
                Obj::Compositor => {
                    wl.compositor = id;
                    wl.compositor_version = version.min(max);
                }
                Obj::Output => {
                    wl.outputs.insert(id, 1);
                }
                Obj::Shm => wl.shm = id,
                Obj::WmBase => wl.wm_base = id,
                Obj::Seat => wl.seat = id,
                Obj::DeviceManager => wl.device_manager = id,
                Obj::PrimaryManager => wl.primary_manager = id,
                Obj::Viewporter => wl.viewporter = id,
                Obj::CursorShapeManager => wl.shape_manager = id,
                Obj::FractionalManager => wl.fractional_manager = id,
                _ => wl.decoration_manager = id,
            }
        }
        if wl.compositor == 0 || wl.shm == 0 || wl.wm_base == 0 {
            return Err(io::Error::other(
                "kompozitorda wl_compositor, wl_shm yoki xdg_wm_base yo'q",
            ));
        }
        if wl.device_manager != 0 && wl.seat != 0 {
            wl.data_device = wl.new_id(Obj::DataDevice);
            let (dm, dd, seat) = (wl.device_manager, wl.data_device, wl.seat);
            wl.send(Msg::new(dm, 1).u(dd).u(seat))?;
        }
        if wl.primary_manager != 0 && wl.seat != 0 {
            wl.primary_device = wl.new_id(Obj::PrimaryDevice);
            let (pm, pd, seat) = (wl.primary_manager, wl.primary_device, wl.seat);
            wl.send(Msg::new(pm, 1).u(pd).u(seat))?; // get_device
        }

        wl.surface = wl.new_id(Obj::Surface);
        let (comp, surface) = (wl.compositor, wl.surface);
        wl.send(Msg::new(comp, 0).u(surface))?;
        // Kasrli masshtab: bufer kerakli o'lchamda, kompozitor uni oyna
        // o'lchamiga moslaydi (`set_destination`), `set_buffer_scale` ishlatilmaydi.
        if wl.viewporter != 0 && wl.fractional_manager != 0 {
            wl.viewport = wl.new_id(Obj::Viewport);
            let (vp, v) = (wl.viewporter, wl.viewport);
            wl.send(Msg::new(vp, 1).u(v).u(surface))?; // get_viewport
            let fr = wl.new_id(Obj::Fractional);
            let fm = wl.fractional_manager;
            wl.send(Msg::new(fm, 1).u(fr).u(surface))?; // get_fractional_scale
        }
        wl.xdg_surface = wl.new_id(Obj::XdgSurface);
        let (base, xs) = (wl.wm_base, wl.xdg_surface);
        wl.send(Msg::new(base, 2).u(xs).u(surface))?;
        wl.toplevel = wl.new_id(Obj::Toplevel);
        let top = wl.toplevel;
        wl.send(Msg::new(xs, 1).u(top))?;
        wl.send(Msg::new(top, 2).s(title))?; // set_title
        wl.send(Msg::new(top, 3).s("nur"))?; // set_app_id
        wl.send(Msg::new(top, 8).i(240).i(240))?; // set_min_size
        if wl.decoration_manager != 0 && std::env::var("NUR_CSD").is_err() {
            let deco = wl.new_id(Obj::Decoration);
            let dm = wl.decoration_manager;
            wl.send(Msg::new(dm, 1).u(deco).u(top))?;
            wl.send(Msg::new(deco, 1).u(2))?; // set_mode(server_side)
        } else {
            // Ramkani o'zimiz chizamiz: oyna sarlavha balandligiga kattaroq.
            wl.csd = true;
            wl.size.1 += deco::HEIGHT as u32;
        }
        wl.send(Msg::new(surface, 6))?; // commit: birinchi configure'ni so'rash
        while !wl.configured {
            wl.read(None)?;
        }
        wl.cursor_surface = wl.new_id(Obj::Surface);
        let cs = wl.cursor_surface;
        wl.send(Msg::new(comp, 0).u(cs))?;
        wl.emit_size();
        Ok(wl)
    }

    /// Sarlavha balandligi (mantiqiy px; ramkani kompozitor chizsa — 0).
    fn bar_h(&self) -> u32 {
        if self.csd && !self.fullscreen {
            deco::HEIGHT as u32
        } else {
            0
        }
    }

    /// Mantiqiy px → fizik px.
    fn phys(&self, v: u32) -> usize {
        (v as f32 * self.scale).round() as usize
    }

    /// Ilova qismining fizik o'lchami haqida xabar.
    fn emit_size(&mut self) {
        let (w, h) = self.size;
        let h = h.saturating_sub(self.bar_h()).max(1);
        let (pw, ph) = (self.phys(w) as u32, self.phys(h) as u32);
        self.events.push(WinEvent::Resize(pw, ph));
    }

    /// Sarlavhani qayta chizish kerak.
    fn invalidate_bar(&mut self) {
        self.bar_cache = None;
        for b in &mut self.bufs {
            b.bar_stale = true;
        }
        self.events.push(WinEvent::Refresh);
    }

    /// Masshtab: kompozitor tavsiyasi, bo'lmasa oyna turgan ekranlarning eng kattasi.
    fn update_scale(&mut self) -> io::Result<()> {
        let from_outputs = self
            .entered
            .iter()
            .filter_map(|o| self.outputs.get(o))
            .copied()
            .max();
        let whole = self
            .preferred_scale
            .or(from_outputs)
            .unwrap_or(1)
            .clamp(1, 4) as f32;
        let (scale, allowed) = match self.fraction {
            Some(f) if self.viewport != 0 => (f.clamp(0.5, 4.0), true),
            _ => (whole, self.compositor_version >= 3),
        };
        if (scale - self.scale).abs() > 0.001 && allowed {
            self.scale = scale;
            self.events.push(WinEvent::Scale(scale));
            self.emit_size();
            self.invalidate_bar();
            self.shown_cursor = None;
            self.apply_cursor()?;
        }
        Ok(())
    }

    /// Sichqoncha harakati (mantiqiy koordinatalar): sarlavha yoki ilova.
    fn pointer_moved(&mut self, x: f32, y: f32) {
        self.pointer_at = (x, y);
        let in_bar = self.csd && y < self.bar_h() as f32 && !self.content_pressed;
        if in_bar {
            if !self.in_bar {
                self.events.push(WinEvent::Leave);
            }
            let hover = Some(self.bar.hit(x, y, self.size.0 as f32)).filter(|p| *p != Part::Bar);
            if hover != self.bar.hover {
                self.bar.hover = hover;
                self.invalidate_bar();
            }
        } else {
            if self.bar.hover.is_some() {
                self.bar.hover = None;
                self.invalidate_bar();
            }
            let k = self.scale;
            self.events
                .push(WinEvent::Motion(x * k, (y - self.bar_h() as f32) * k));
        }
        self.in_bar = in_bar;
    }

    /// Oyna chetida bosilsa — o'lchamni o'zgartirish yo'nalishi (xdg_toplevel.resize_edge).
    fn edge_at(&self, x: f32, y: f32) -> u32 {
        if !self.csd || self.bar.maximized || self.fullscreen {
            return 0;
        }
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let m = 6.0;
        let mut e = 0;
        if y < 3.0 {
            e |= 1;
        } else if y > h - m {
            e |= 2;
        }
        if x < m {
            e |= 4;
        } else if x > w - m {
            e |= 8;
        }
        e
    }

    fn pointer_button(&mut self, pressed: bool) -> io::Result<()> {
        let (x, y) = self.pointer_at;
        let k = self.scale;
        let (cx, cy) = (x * k, (y - self.bar_h() as f32) * k);
        if !pressed {
            if self.content_pressed {
                self.content_pressed = false;
                self.events.push(WinEvent::Up(cx, cy));
            } else if let Some(part) = self.bar_pressed.take()
                && self.in_bar
                && self.bar.hit(x, y, self.size.0 as f32) == part
            {
                let top = self.toplevel;
                match part {
                    Part::Close => self.events.push(WinEvent::Close),
                    Part::Maximize if self.bar.maximized => self.send(Msg::new(top, 10))?,
                    Part::Maximize => self.send(Msg::new(top, 9))?,
                    Part::Minimize => self.send(Msg::new(top, 13))?,
                    Part::Bar => {}
                }
            }
            return Ok(());
        }
        let (top, seat, serial) = (self.toplevel, self.seat, self.serial);
        let edge = self.edge_at(x, y);
        if edge != 0 {
            return self.send(Msg::new(top, 6).u(seat).u(serial).u(edge)); // resize
        }
        if !self.in_bar {
            self.content_pressed = true;
            self.events.push(WinEvent::Down(cx, cy));
            return Ok(());
        }
        match self.bar.hit(x, y, self.size.0 as f32) {
            Part::Bar => {
                // Ikki marta bosish — kattalashtirish; aks holda oynani surish.
                let double = self
                    .last_bar_click
                    .is_some_and(|t| t.elapsed() < Duration::from_millis(400));
                self.last_bar_click = Some(Instant::now());
                if double {
                    self.last_bar_click = None;
                    let op = if self.bar.maximized { 10 } else { 9 };
                    self.send(Msg::new(top, op))?;
                } else {
                    self.send(Msg::new(top, 5).u(seat).u(serial))?; // move
                }
            }
            part => self.bar_pressed = Some(part),
        }
        Ok(())
    }

    fn new_id(&mut self, obj: Obj) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.objs.insert(id, obj);
        id
    }

    fn send(&mut self, mut m: Msg) -> io::Result<()> {
        let size = m.buf.len() as u32;
        let op = u32::from_ne_bytes([m.buf[4], m.buf[5], m.buf[6], m.buf[7]]);
        m.buf[4..8].copy_from_slice(&((size << 16) | op).to_ne_bytes());
        let mut sent = send_with_fds(&self.sock, &m.buf, &m.fds)?;
        while sent < m.buf.len() {
            sent += send_with_fds(&self.sock, &m.buf[sent..], &[])?;
        }
        Ok(())
    }

    /// Kompozitor barcha oldingi so'rovlarni bajarguncha kutadi.
    fn roundtrip(&mut self) -> io::Result<()> {
        let cb = self.new_id(Obj::SyncDone);
        self.synced = false;
        self.send(Msg::new(1, 0).u(cb))?;
        while !self.synced {
            self.read(None)?;
        }
        Ok(())
    }

    /// Soketdan o'qib, to'liq kelgan xabarlarni qayta ishlaydi.
    /// `timeout`: `None` — kutadi; `Some(0)` — faqat tayyorini oladi.
    fn read(&mut self, timeout: Option<Duration>) -> io::Result<usize> {
        let mut tmp = [0u8; 8192];
        match timeout {
            None => {
                self.sock.set_nonblocking(false)?;
                self.sock.set_read_timeout(None)?;
            }
            Some(t) if t.is_zero() => self.sock.set_nonblocking(true)?,
            Some(t) => {
                self.sock.set_nonblocking(false)?;
                self.sock.set_read_timeout(Some(t))?;
            }
        }
        let n = match recv_with_fds(&self.sock, &mut tmp, &mut self.fds) {
            Ok(n) => {
                self.rbuf.extend_from_slice(&tmp[..n]);
                n
            }
            Err(e)
                if timeout.is_some()
                    && matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
            {
                0
            }
            Err(e) => return Err(e),
        };
        self.sock.set_nonblocking(false)?;
        self.dispatch_all()?;
        Ok(n)
    }

    fn dispatch_all(&mut self) -> io::Result<()> {
        while self.rbuf.len() >= 8 {
            let word = u32::from_ne_bytes([self.rbuf[4], self.rbuf[5], self.rbuf[6], self.rbuf[7]]);
            let size = (word >> 16) as usize;
            if size < 8 {
                return Err(io::Error::other("Wayland: noto'g'ri xabar"));
            }
            if self.rbuf.len() < size {
                break;
            }
            let msg: Vec<u8> = self.rbuf.drain(..size).collect();
            let object = u32::from_ne_bytes([msg[0], msg[1], msg[2], msg[3]]);
            self.dispatch(object, (word & 0xffff) as u16, &msg[8..])?;
        }
        Ok(())
    }

    fn dispatch(&mut self, object: u32, op: u16, data: &[u8]) -> io::Result<()> {
        let Some(&obj) = self.objs.get(&object) else {
            return Ok(());
        };
        let mut a = Args { d: data, at: 0 };
        match (obj, op) {
            (Obj::Display, 0) => {
                let (id, code) = (a.u(), a.u());
                let text = a.s();
                return Err(io::Error::other(format!(
                    "Wayland xatosi: obyekt {id}, kod {code}: {text}"
                )));
            }
            (Obj::Display, 1) => {
                let id = a.u();
                self.objs.remove(&id);
            }
            (Obj::Registry, 0) => {
                let name = a.u();
                let iface = a.s();
                let version = a.u();
                self.globals.push((name, iface, version));
            }
            (Obj::SyncDone, 0) => self.synced = true,
            (Obj::FrameDone, 0) => self.frame_pending = false,
            (Obj::Buffer, 0) => {
                if let Some(b) = self.bufs.iter_mut().find(|b| b.id == object) {
                    b.busy = false;
                }
            }
            (Obj::WmBase, 0) => {
                let serial = a.u();
                let base = self.wm_base;
                self.send(Msg::new(base, 3).u(serial))?; // pong
            }
            (Obj::XdgSurface, 0) => {
                let serial = a.u();
                let xs = self.xdg_surface;
                self.send(Msg::new(xs, 4).u(serial))?; // ack_configure
                self.configured = true;
                let size = self.pending_size.take().unwrap_or(self.size);
                if size != self.size || std::mem::take(&mut self.reflow) {
                    self.size = size;
                    self.emit_size();
                    self.bar_cache = None;
                }
            }
            (Obj::Toplevel, 0) => {
                let (w, h) = (a.i(), a.i());
                if w > 0 && h > 0 {
                    self.pending_size = Some((w as u32, h as u32));
                }
                // Holatlar: 1 — kattalashtirilgan, 4 — faol.
                let states: Vec<u32> = a
                    .arr()
                    .chunks_exact(4)
                    .map(|b| u32::from_ne_bytes([b[0], b[1], b[2], b[3]]))
                    .collect();
                let (maximized, active) = (states.contains(&1), states.contains(&4));
                // 2 — to'liq ekran.
                let full = states.contains(&2);
                if full != self.fullscreen {
                    if full {
                        if !self.bar.maximized {
                            self.floating = self.size;
                        }
                    } else if w <= 0 || h <= 0 {
                        self.pending_size = Some(self.floating);
                    }
                    self.fullscreen = full;
                    // Sarlavha qo'shiladi/olinadi: o'lcham bir xil bo'lsa ham qayta hisob.
                    self.reflow = true;
                }
                if maximized && !self.bar.maximized {
                    self.floating = self.size;
                } else if !maximized && self.bar.maximized && (w <= 0 || h <= 0) {
                    self.pending_size = Some(self.floating);
                }
                if (maximized, active) != (self.bar.maximized, self.bar.active) {
                    self.bar.maximized = maximized;
                    self.bar.active = active;
                    if self.csd {
                        self.invalidate_bar();
                    }
                }
            }
            (Obj::Decoration, 0) => {
                // Kompozitor rejimni o'zi tanlaydi: 1 — ramkani biz chizamiz.
                let csd = a.u() == 1;
                if csd != self.csd {
                    self.csd = csd;
                    if csd {
                        self.size.1 += deco::HEIGHT as u32;
                    } else {
                        self.size.1 = self.size.1.saturating_sub(deco::HEIGHT as u32);
                    }
                    self.emit_size();
                    self.invalidate_bar();
                }
            }
            (Obj::Output, 3) => {
                let factor = a.i().max(1) as u32;
                self.outputs.insert(object, factor);
                self.update_scale()?;
            }
            (Obj::Surface, 0 | 1) if object == self.surface => {
                let output = a.u();
                self.entered.retain(|o| *o != output);
                if op == 0 {
                    self.entered.push(output);
                }
                self.update_scale()?;
            }
            (Obj::Fractional, 0) => {
                self.fraction = Some(a.u() as f32 / 120.0);
                self.update_scale()?;
            }
            (Obj::Surface, 2) if object == self.surface => {
                self.preferred_scale = Some(a.i().max(1) as u32);
                self.update_scale()?;
            }
            (Obj::Toplevel, 1) => self.events.push(WinEvent::Close),
            (Obj::Seat, 0) => {
                let caps = a.u();
                let seat = self.seat;
                if caps & 1 != 0 && self.pointer == 0 {
                    self.pointer = self.new_id(Obj::Pointer);
                    let p = self.pointer;
                    self.send(Msg::new(seat, 0).u(p))?;
                    if self.shape_manager != 0 {
                        self.shape_device = self.new_id(Obj::CursorShapeDevice);
                        let (m, d) = (self.shape_manager, self.shape_device);
                        self.send(Msg::new(m, 1).u(d).u(p))?; // get_pointer
                    }
                }
                if caps & 2 != 0 && self.keyboard == 0 {
                    self.keyboard = self.new_id(Obj::Keyboard);
                    let k = self.keyboard;
                    self.send(Msg::new(seat, 1).u(k))?;
                }
            }
            (Obj::Pointer, 0) => {
                // enter: kursorni o'rnatamiz.
                let serial = a.u();
                let _surface = a.u();
                let (x, y) = (a.f(), a.f());
                self.enter_serial = serial;
                self.shown_cursor = None;
                self.in_bar = false;
                self.pointer_moved(x, y);
                self.apply_cursor()?;
            }
            (Obj::Pointer, 1) => {
                self.events.push(WinEvent::Leave);
                if self.bar.hover.take().is_some() {
                    self.invalidate_bar();
                }
            }
            (Obj::Pointer, 2) => {
                let _time = a.u();
                let (x, y) = (a.f(), a.f());
                self.pointer_moved(x, y);
                // Sarlavha chetlari kursori (ilova kursori sikldan keladi).
                self.apply_cursor()?;
            }
            (Obj::Pointer, 3) => {
                let serial = a.u();
                let _time = a.u();
                let (button, state) = (a.u(), a.u());
                self.serial = serial;
                if button == 0x110 {
                    // BTN_LEFT
                    self.pointer_button(state == 1)?;
                } else if button == 0x112 && state == 1 && !self.in_bar {
                    // BTN_MIDDLE: PRIMARY'ni qo'yish.
                    let ((x, y), k) = (self.pointer_at, self.scale);
                    let y = y - self.bar_h() as f32;
                    self.events.push(WinEvent::Middle(x * k, y * k));
                } else if matches!(button, 0x113..=0x116) && state == 1 {
                    // BTN_SIDE/BTN_BACK — orqaga, BTN_EXTRA/BTN_FORWARD — oldinga.
                    self.events
                        .push(WinEvent::Nav(matches!(button, 0x114 | 0x115)));
                } else if button == 0x111 && state == 1 && !self.in_bar {
                    // BTN_RIGHT: kontekst menyusi.
                    let ((x, y), k) = (self.pointer_at, self.scale);
                    let y = y - self.bar_h() as f32;
                    self.events.push(WinEvent::Context(x * k, y * k));
                }
            }
            (Obj::Pointer, 4) => {
                let time = a.u();
                let (axis, value) = (a.u(), a.f());
                // Touchpad (1 — barmoq, 2 — uzluksiz): qiymat — aniq piksellar.
                if matches!(self.axis_src, 1 | 2) && !self.in_bar {
                    let (x, y) = self.pointer_at;
                    let k = self.scale;
                    let y = y - self.bar_h() as f32;
                    let (dx, dy) = if axis == 0 {
                        (0.0, value)
                    } else {
                        (value, 0.0)
                    };
                    self.events.push(WinEvent::Pan(x * k, y * k, dx, dy));
                    if axis == 0 {
                        self.pan_hist.retain(|(t, _)| time.wrapping_sub(*t) < 150);
                        self.pan_hist.push((time, value));
                    }
                } else if !self.in_bar {
                    // Bir pog'ona ≈ 10–15 birlik; X11'dagidek ~60 px. 1 — gorizontal o'q.
                    let (x, y) = self.pointer_at;
                    let k = self.scale;
                    let y = y - self.bar_h() as f32;
                    self.events.push(if axis == 0 {
                        WinEvent::Wheel(x * k, y * k, value * 5.0)
                    } else {
                        WinEvent::WheelX(x * k, y * k, value * 5.0)
                    });
                }
            }
            // axis_source: keyingi axis voqealari qaysi qurilmadan.
            (Obj::Pointer, 6) => self.axis_src = a.u(),
            // axis_stop: barmoqlar uzildi — oxirgi ~100 ms tezligi bilan inersiya.
            (Obj::Pointer, 7) => {
                let (time, axis) = (a.u(), a.u());
                if axis == 0 {
                    let recent: Vec<(u32, f32)> = self
                        .pan_hist
                        .drain(..)
                        .filter(|(t, _)| time.wrapping_sub(*t) < 100)
                        .collect();
                    if recent.len() >= 2 {
                        let span = recent[recent.len() - 1].0.wrapping_sub(recent[0].0).max(8);
                        // Birinchi namuna oraliq boshi: uning siljishi hisobga olinmaydi.
                        let dist: f32 = recent[1..].iter().map(|r| r.1).sum();
                        let v = dist / span as f32;
                        let (x, y) = self.pointer_at;
                        let k = self.scale;
                        let y = y - self.bar_h() as f32;
                        self.events.push(WinEvent::Fling(x * k, y * k, v));
                    }
                }
            }
            // frame: guruh tugadi — manba keyingi guruhda qayta keladi.
            (Obj::Pointer, 5) => self.axis_src = 0,
            (Obj::Keyboard, 0) => {
                let format = a.u();
                let size = a.u() as usize;
                let fd = self.fds.pop_front();
                if format == 1
                    && let Some(fd) = fd
                {
                    let mut text = Vec::with_capacity(size);
                    File::from(fd).take(size as u64).read_to_end(&mut text)?;
                    let text = String::from_utf8_lossy(&text);
                    self.keymap = Some(Keymap::parse(text.trim_end_matches('\0')));
                }
            }
            (Obj::Keyboard, 1) => self.serial = a.u(),
            (Obj::Keyboard, 2) => self.held = None,
            (Obj::Keyboard, 3) => {
                let serial = a.u();
                let _time = a.u();
                let (key, state) = (a.u(), a.u());
                self.serial = serial;
                if state == 1 {
                    let keysym = self.press(key);
                    // Modifikatorlar va o'lik tugmalar takrorlanmaydi.
                    let modifier = (0xffe1..=0xffee).contains(&keysym)
                        || (0xfe01..=0xfe0f).contains(&keysym)
                        || crate::x11::is_dead(keysym);
                    self.held = (!modifier && self.repeat.0 > 0).then(|| {
                        (
                            key,
                            Instant::now() + Duration::from_millis(self.repeat.1.max(0) as u64),
                        )
                    });
                } else if self.held.is_some_and(|(k, _)| k == key) {
                    self.held = None;
                }
            }
            (Obj::Keyboard, 4) => {
                let _serial = a.u();
                let (depressed, latched, locked, group) = (a.u(), a.u(), a.u(), a.u());
                self.mods = depressed | latched | locked;
                self.locked = locked;
                self.group = group;
            }
            (Obj::Keyboard, 5) => self.repeat = (a.i(), a.i()),
            (Obj::DataDevice, 0) => {
                let id = a.u();
                self.objs.insert(id, Obj::Offer);
                self.offers.insert(id, Vec::new());
            }
            (Obj::DataDevice, 5) => {
                let id = a.u();
                if let Some(old) = self.selection.take()
                    && old != id
                {
                    self.drop_offer(old)?;
                }
                self.selection = (id != 0).then_some(id);
            }
            (Obj::PrimaryDevice, 0) => {
                let id = a.u();
                self.objs.insert(id, Obj::PrimaryOffer);
                self.offers.insert(id, Vec::new());
            }
            (Obj::PrimaryDevice, 1) => {
                let id = a.u();
                if let Some(old) = self.primary_selection.take()
                    && old != id
                {
                    self.drop_offer(old)?;
                }
                self.primary_selection = (id != 0).then_some(id);
            }
            (Obj::Offer | Obj::PrimaryOffer, 0) => {
                let mime = a.s();
                if let Some(list) = self.offers.get_mut(&object) {
                    list.push(mime);
                }
            }
            (Obj::Source, 1) | (Obj::PrimarySource, 0) => {
                let _mime = a.s();
                if let Some(fd) = self.fds.pop_front() {
                    let owned = if self.objs.get(&object) == Some(&Obj::Source) {
                        &self.owned
                    } else {
                        &self.primary_owned
                    };
                    let text = owned.clone().unwrap_or_default();
                    // Qabul qiluvchi o'qimasa ham bloklanmaslik uchun alohida oqimda.
                    std::thread::spawn(move || {
                        let _ = File::from(fd).write_all(text.as_bytes());
                    });
                }
            }
            (Obj::Source, 2) => {
                // cancelled: bufer endi boshqa dasturda.
                if self.source == object {
                    self.source = 0;
                    self.owned = None;
                }
                self.send(Msg::new(object, 1))?; // destroy
            }
            (Obj::PrimarySource, 1) => {
                if self.primary_source == object {
                    self.primary_source = 0;
                    self.primary_owned = None;
                }
                self.send(Msg::new(object, 1))?; // destroy
            }
            _ => {}
        }
        Ok(())
    }

    fn drop_offer(&mut self, id: u32) -> io::Result<()> {
        self.offers.remove(&id);
        match self.objs.get(&id) {
            Some(Obj::PrimaryOffer) => self.send(Msg::new(id, 1))?,
            Some(_) => self.send(Msg::new(id, 2))?, // wl_data_offer.destroy
            None => {}
        }
        Ok(())
    }

    /// Bosilgan tugma: keysym'ni topib, voqea qo'shadi.
    fn press(&mut self, key: u32) -> u32 {
        let Some(map) = &self.keymap else { return 0 };
        let keysym = map.keysym(key + 8, self.mods, self.locked, self.group);
        if keysym != 0 {
            self.events.push(WinEvent::Key {
                keysym,
                shift: self.mods & 1 != 0,
                ctrl: self.mods & 4 != 0,
            });
        }
        keysym
    }

    /// Umumiy xotira fayli: `XDG_RUNTIME_DIR`da yaratib, darhol o'chiramiz.
    fn shm_file(size: u64) -> io::Result<File> {
        let dir = std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into());
        for n in 0..100u32 {
            let path =
                std::path::Path::new(&dir).join(format!("nur-shm-{}-{n}", std::process::id()));
            match std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(f) => {
                    let _ = std::fs::remove_file(&path);
                    f.set_len(size)?;
                    return Ok(f);
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::other("umumiy xotira fayli yaratilmadi"))
    }

    /// Kadrlar uchun ikki bufer (o'lcham o'zgarganda qayta).
    fn alloc_buffers(&mut self, w: usize, h: usize) -> io::Result<()> {
        for b in std::mem::take(&mut self.bufs) {
            self.send(Msg::new(b.id, 0))?; // wl_buffer.destroy
        }
        if self.pool != 0 {
            let pool = self.pool;
            self.send(Msg::new(pool, 1))?; // wl_shm_pool.destroy
        }
        let one = (w * h * 4) as u64;
        let file = Self::shm_file(one * 2)?;
        self.pool = self.new_id(Obj::Pool);
        let (shm, pool) = (self.shm, self.pool);
        self.send(
            Msg::new(shm, 0)
                .u(pool)
                .fd(file.as_raw_fd())
                .i((one * 2) as i32),
        )?;
        for i in 0..2u64 {
            let id = self.new_id(Obj::Buffer);
            // create_buffer: offset, w, h, stride, XRGB8888 (1).
            self.send(
                Msg::new(pool, 0)
                    .u(id)
                    .i((one * i) as i32)
                    .i(w as i32)
                    .i(h as i32)
                    .i((w * 4) as i32)
                    .u(1),
            )?;
            self.bufs.push(Buf {
                id,
                busy: false,
                offset: one * i,
                stale: Some((0, 0, w, h)),
                bar_stale: true,
            });
        }
        self.pool_file = Some(file);
        self.buf_size = (w, h);
        Ok(())
    }

    /// Kursor rasmi (o'zimiz chizamiz — kompozitor `wp_cursor_shape_v1` bermasa):
    /// har bir shakl va masshtab uchun bir marta bufer yaratiladi.
    /// Natija: bufer va sezgir nuqta (mantiqiy px).
    fn cursor_buffer(&mut self, shape: Cursor, k: usize) -> io::Result<(u32, i32, i32)> {
        if let Some(&(b, hx, hy)) = self.cursor_cache.get(&(shape, k)) {
            return Ok((b, hx, hy));
        }
        let (cw, ch, hx, hy, cells) = cursor_image(shape);
        let (w, h) = (cw * k, ch * k);
        let mut px = vec![0u8; w * h * 4];
        for y in 0..ch {
            for x in 0..cw {
                let argb: u32 = match cells[y * cw + x] {
                    1 => 0xff00_0000,
                    2 => 0xffff_ffff,
                    _ => continue,
                };
                for dy in 0..k {
                    for dx in 0..k {
                        let at = ((y * k + dy) * w + x * k + dx) * 4;
                        px[at..at + 4].copy_from_slice(&argb.to_le_bytes());
                    }
                }
            }
        }
        let file = Self::shm_file(px.len() as u64)?;
        file.write_all_at(&px, 0)?;
        let pool = self.new_id(Obj::Pool);
        let shm = self.shm;
        self.send(
            Msg::new(shm, 0)
                .u(pool)
                .fd(file.as_raw_fd())
                .i(px.len() as i32),
        )?;
        let buffer = self.new_id(Obj::Buffer);
        // ARGB8888 (0).
        self.send(
            Msg::new(pool, 0)
                .u(buffer)
                .i(0)
                .i(w as i32)
                .i(h as i32)
                .i((w * 4) as i32)
                .u(0),
        )?;
        self.send(Msg::new(pool, 1))?; // wl_shm_pool.destroy (bufer qoladi)
        let r = (buffer, hx as i32, hy as i32);
        self.cursor_cache.insert((shape, k), r);
        Ok(r)
    }

    /// Ko'rsatiladigan kursor: sarlavha chetida — o'lcham o'zgartirish, sarlavhada —
    /// strelka, aks holda — ilova so'ragani.
    fn wanted_cursor(&self) -> Cursor {
        let (x, y) = self.pointer_at;
        match self.edge_at(x, y) {
            0 if self.in_bar => Cursor::Default,
            0 => self.app_cursor,
            1 | 2 => Cursor::NsResize,
            4 | 8 => Cursor::EwResize,
            5 | 10 => Cursor::NwseResize,
            _ => Cursor::NeswResize,
        }
    }

    /// Kursorni yangilaydi (o'zgargan bo'lsa).
    fn apply_cursor(&mut self) -> io::Result<()> {
        let shape = self.wanted_cursor();
        if self.pointer == 0 || self.shown_cursor == Some(shape) {
            return Ok(());
        }
        self.shown_cursor = Some(shape);
        let serial = self.enter_serial;
        if self.shape_device != 0 {
            let code = match shape {
                Cursor::Auto | Cursor::Default => 1,
                Cursor::Pointer => 4,
                Cursor::Text => 9,
                Cursor::Move => 13,
                Cursor::NotAllowed => 15,
                Cursor::Grab => 16,
                Cursor::Grabbing => 17,
                Cursor::EwResize => 26,
                Cursor::NsResize => 27,
                Cursor::NeswResize => 28,
                Cursor::NwseResize => 29,
            };
            let d = self.shape_device;
            return self.send(Msg::new(d, 1).u(serial).u(code)); // set_shape
        }
        // HiDPI: har bir nuqta `k × k` piksel (kasrli masshtabda — yuqoriga yaxlitlab).
        let k = self.scale.ceil().max(1.0) as usize;
        let (buffer, hx, hy) = self.cursor_buffer(shape, k)?;
        let (cs, p) = (self.cursor_surface, self.pointer);
        if self.compositor_version >= 3 {
            self.send(Msg::new(cs, 8).i(k as i32))?; // set_buffer_scale
        }
        self.send(Msg::new(cs, 1).u(buffer).i(0).i(0))?; // attach
        self.send(Msg::new(cs, 2).i(0).i(0).i(64).i(64))?; // damage
        self.send(Msg::new(cs, 6))?; // commit
        self.send(Msg::new(p, 0).u(serial).u(cs).i(hx).i(hy)) // set_cursor
    }
}

/// Kursor rasmi: kenglik, balandlik, sezgir nuqta, kataklar (0 — bo'sh, 1 — qora,
/// 2 — oq). Strelka va qo'l — chizilgan; qolganlari qora shakl + oq hoshiya.
fn cursor_image(shape: Cursor) -> (usize, usize, usize, usize, Vec<u8>) {
    const ARROW: [&str; 19] = [
        "X           ",
        "XX          ",
        "X.X         ",
        "X..X        ",
        "X...X       ",
        "X....X      ",
        "X.....X     ",
        "X......X    ",
        "X.......X   ",
        "X........X  ",
        "X.........X ",
        "X......XXXXX",
        "X...X..X    ",
        "X..XX..X    ",
        "X.X  X..X   ",
        "XX   X..X   ",
        "X     X..X  ",
        "      X..X  ",
        "       XX   ",
    ];
    const HAND: [&str; 19] = [
        "     XX          ",
        "    X..X         ",
        "    X..X         ",
        "    X..X         ",
        "    X..XXX       ",
        "    X..X..XXX    ",
        "    X..X..X..XX  ",
        "XX  X..X..X..X.X ",
        "X..XX........X..X",
        "X...X...........X",
        " X..............X",
        "  X.............X",
        "  X............X ",
        "   X...........X ",
        "   X..........X  ",
        "    X.........X  ",
        "    X........X   ",
        "     X.......X   ",
        "     XXXXXXXXX   ",
    ];
    let art = |rows: &[&str], hx: usize, hy: usize| {
        let w = rows[0].len() + 2;
        let h = rows.len() + 2;
        let mut cells = vec![0u8; w * h];
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                cells[(y + 1) * w + x + 1] = match c {
                    'X' => 1,
                    '.' => 2,
                    _ => 0,
                };
            }
        }
        (w, h, hx + 1, hy + 1, cells)
    };
    // Qora shakl (`core`) va uning atrofida 1 px oq hoshiya.
    let outlined = |w: usize, h: usize, hx: usize, hy: usize, core: &dyn Fn(i32, i32) -> bool| {
        let (ow, oh) = (w + 2, h + 2);
        let mut cells = vec![0u8; ow * oh];
        let inside =
            |x: i32, y: i32| x >= 0 && y >= 0 && x < w as i32 && y < h as i32 && core(x, y);
        for y in 0..oh as i32 {
            for x in 0..ow as i32 {
                let (cx, cy) = (x - 1, y - 1);
                cells[y as usize * ow + x as usize] = if inside(cx, cy) {
                    1
                } else if (-1..=1).any(|dy| (-1..=1).any(|dx| inside(cx + dx, cy + dy))) {
                    2
                } else {
                    0
                };
            }
        }
        (ow, oh, hx + 1, hy + 1, cells)
    };
    // Gorizontal ikki tomonlama strelka (17×9).
    let ew = |x: i32, y: i32| {
        let d = (y - 4).abs();
        (y == 4 && (1..=15).contains(&x)) || (x <= 4 && d <= x) || (x >= 12 && d <= 16 - x)
    };
    match shape {
        Cursor::Auto | Cursor::Default => art(&ARROW, 0, 0),
        Cursor::Pointer | Cursor::Grab | Cursor::Grabbing => art(&HAND, 5, 0),
        Cursor::Text => outlined(7, 17, 3, 8, &|x, y| {
            x == 3 && (1..16).contains(&y) || ((y == 0 || y == 16) && x != 3 && x != 0 && x != 6)
        }),
        Cursor::EwResize => outlined(17, 9, 8, 4, &ew),
        Cursor::NsResize => outlined(9, 17, 4, 8, &|x, y| ew(y, x)),
        Cursor::Move => outlined(17, 17, 8, 8, &|x, y| ew(x, y - 4) || ew(y, x - 4)),
        Cursor::NwseResize | Cursor::NeswResize => {
            let flip = shape == Cursor::NeswResize;
            outlined(15, 15, 7, 7, &move |x, y| {
                let x = if flip { 14 - x } else { x };
                ((2..=12).contains(&x) && x == y)
                    || (x >= 1 && y >= 1 && x + y <= 7)
                    || (x <= 13 && y <= 13 && (14 - x) + (14 - y) <= 7)
            })
        }
        Cursor::NotAllowed => outlined(15, 15, 7, 7, &|x, y| {
            let (dx, dy) = (x - 7, y - 7);
            let r2 = dx * dx + dy * dy;
            (36..=56).contains(&r2) || (r2 < 36 && (dx - dy).abs() <= 1)
        }),
    }
}

impl Window for Wl {
    fn shift_held(&self) -> bool {
        self.mods & 1 != 0
    }

    fn ctrl_held(&self) -> bool {
        self.mods & 4 != 0
    }

    fn set_maximized(&mut self) -> io::Result<()> {
        self.send(Msg::new(self.toplevel, 9))
    }

    fn maximized(&mut self) -> bool {
        self.bar.maximized || self.fullscreen
    }

    fn floating_size(&self) -> Option<(u32, u32)> {
        let (w, h) = self.floating;
        let h = h.saturating_sub(if self.csd { deco::HEIGHT as u32 } else { 0 });
        Some((self.phys(w) as u32, self.phys(h) as u32))
    }

    fn toggle_fullscreen(&mut self) -> io::Result<()> {
        // xdg_toplevel: 11 — set_fullscreen(output: null), 12 — unset_fullscreen.
        if self.fullscreen {
            self.send(Msg::new(self.toplevel, 12))
        } else {
            self.send(Msg::new(self.toplevel, 11).u(0))
        }
    }

    fn set_title(&mut self, title: &str) -> io::Result<()> {
        if self.bar.title != title {
            self.send(Msg::new(self.toplevel, 2).s(title))?; // set_title
            self.bar.title = title.to_owned();
            self.invalidate_bar();
        }
        Ok(())
    }

    fn poll(&mut self, timeout: Duration) -> io::Result<Vec<WinEvent>> {
        let mut timeout = timeout;
        if let Some((_, next)) = self.held {
            timeout = timeout.min(next.saturating_duration_since(Instant::now()));
        }
        if self.paste_rx.is_some() {
            timeout = timeout.min(Duration::from_millis(10));
        }
        if self.events.is_empty() {
            self.read(Some(timeout.max(Duration::from_millis(1))))?;
        }
        // Qolganini kutmasdan o'qib olamiz.
        while self.read(Some(Duration::ZERO))? > 0 {}
        // Tugmani bosib turish: takrorlash.
        if let Some((key, next)) = self.held
            && Instant::now() >= next
        {
            let step = Duration::from_millis(1000 / self.repeat.0.max(1) as u64);
            self.held = Some((key, next + step));
            self.press(key);
        }
        if let Some(rx) = &self.paste_rx {
            match rx.try_recv() {
                Ok(text) => {
                    self.paste_rx = None;
                    self.events.push(WinEvent::Paste(text));
                }
                Err(mpsc::TryRecvError::Disconnected) => self.paste_rx = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        Ok(std::mem::take(&mut self.events))
    }

    fn ready(&self) -> bool {
        !self.frame_pending
    }

    fn present(&mut self, c: &Canvas, region: Region) -> io::Result<bool> {
        let fractional = self.viewport != 0;
        let s = self.scale;
        let k = s.round().max(1.0) as usize;
        let bar_px = self.phys(self.bar_h());
        let (bw, bh) = (c.w, c.h + bar_px);
        // Masshtab o'zgarganda eski o'lchamdagi kadr kelishi mumkin: butun masshtabda
        // bufer o'lchami unga bo'linmasa kompozitor xato beradi, kasrlida esa kadr
        // cho'zilib ko'rinadi — bu kadrni tashlaymiz.
        let content_h = self.size.1.saturating_sub(self.bar_h()).max(1);
        if (!fractional && (bw % k != 0 || bh % k != 0))
            || (fractional && (bw, c.h) != (self.phys(self.size.0), self.phys(content_h)))
        {
            return Ok(true);
        }
        if self.buf_size != (bw, bh) {
            self.alloc_buffers(bw, bh)?;
            self.bar_cache = None;
        }
        // Sarlavha rangi — ilovaning yuqori chetidan.
        if self.csd && !c.px.is_empty() {
            let p = c.px[(2 * c.w + 2).min(c.px.len() - 1)];
            let bg = crate::raster::Color::rgb((p >> 16) as u8, (p >> 8) as u8, p as u8);
            if (bg.r, bg.g, bg.b) != (self.bar.bg.r, self.bar.bg.g, self.bar.bg.b) {
                self.bar.bg = bg;
                self.bar_cache = None;
                for b in &mut self.bufs {
                    b.bar_stale = true;
                }
            }
        }
        let empty = region.2 == 0 || region.3 == 0;
        if !empty {
            for b in &mut self.bufs {
                b.stale = Some(match b.stale {
                    None => region,
                    Some(s) => {
                        let (x0, y0) = (s.0.min(region.0), s.1.min(region.1));
                        let x1 = (s.0 + s.2).max(region.0 + region.2);
                        let y1 = (s.1 + s.3).max(region.1 + region.3);
                        (x0, y0, x1 - x0, y1 - y0)
                    }
                });
            }
        }
        let Some(i) = self.bufs.iter().position(|b| !b.busy) else {
            return Ok(false);
        };
        let Some(file) = &self.pool_file else {
            return Ok(false);
        };
        let offset = self.bufs[i].offset;
        let to_bytes = |px: &[u32]| {
            let mut bytes = Vec::with_capacity(px.len() * 4);
            for p in px {
                bytes.extend_from_slice(&p.to_le_bytes());
            }
            bytes
        };
        // Bu buferda eskirgan qatorlarni yozamiz (to'liq kenglikda — bitta yozuv).
        if let Some((_, y, _, h)) = self.bufs[i].stale.take() {
            let (y0, y1) = (y.min(c.h), (y + h).min(c.h));
            let bytes = to_bytes(&c.px[y0 * c.w..y1 * c.w]);
            file.write_all_at(&bytes, offset + ((bar_px + y0) * c.w * 4) as u64)?;
        }
        let bar_written = bar_px > 0 && self.bufs[i].bar_stale;
        if bar_written {
            let bar = self.bar_cache.get_or_insert_with(|| self.bar.draw(bw, s));
            file.write_all_at(&to_bytes(&bar.px[..bw * bar_px]), offset)?;
            self.bufs[i].bar_stale = false;
        }
        let (surface, id) = (self.surface, self.bufs[i].id);
        self.bufs[i].busy = true;
        if fractional {
            if self.applied_dest != self.size {
                self.applied_dest = self.size;
                let (v, (w, h)) = (self.viewport, self.size);
                self.send(Msg::new(v, 2).i(w as i32).i(h as i32))?; // set_destination
            }
        } else if self.applied_scale != self.scale {
            self.applied_scale = self.scale;
            self.send(Msg::new(surface, 8).i(k as i32))?; // set_buffer_scale
        }
        self.send(Msg::new(surface, 1).u(id).i(0).i(0))?; // attach
        let mut damage = Vec::new();
        if !empty {
            damage.push((region.0, region.1 + bar_px, region.2, region.3));
        }
        if bar_written {
            damage.push((0, 0, bw, bar_px));
        }
        for (x, y, w, h) in damage {
            if self.compositor_version >= 4 {
                // damage_buffer: bufer piksellarida.
                self.send(
                    Msg::new(surface, 9)
                        .i(x as i32)
                        .i(y as i32)
                        .i(w as i32)
                        .i(h as i32),
                )?;
            } else {
                let to = |v: usize, up: bool| {
                    let l = v as f32 / s;
                    (if up { l.ceil() } else { l.floor() }) as usize
                };
                let (x0, y0) = (to(x, false), to(y, false));
                let (x1, y1) = (to(x + w, true), to(y + h, true));
                self.send(
                    Msg::new(surface, 2)
                        .i(x0 as i32)
                        .i(y0 as i32)
                        .i((x1 - x0) as i32)
                        .i((y1 - y0) as i32),
                )?;
            }
        }
        let cb = self.new_id(Obj::FrameDone);
        self.send(Msg::new(surface, 3).u(cb))?; // frame
        self.frame_pending = true;
        self.send(Msg::new(surface, 6))?; // commit
        Ok(true)
    }

    fn set_cursor(&mut self, cursor: Cursor) -> io::Result<()> {
        self.app_cursor = cursor;
        self.apply_cursor()
    }

    fn set_clipboard(&mut self, text: String) -> io::Result<()> {
        if self.data_device == 0 {
            return Ok(());
        }
        if self.source != 0 {
            let old = self.source;
            self.send(Msg::new(old, 1))?; // destroy
        }
        self.source = self.new_id(Obj::Source);
        let (dm, src, dd, serial) = (
            self.device_manager,
            self.source,
            self.data_device,
            self.serial,
        );
        self.send(Msg::new(dm, 0).u(src))?;
        for mime in TEXT_MIMES {
            self.send(Msg::new(src, 0).s(mime))?;
        }
        self.send(Msg::new(dd, 1).u(src).u(serial))?; // set_selection
        self.owned = Some(text);
        Ok(())
    }

    fn request_paste(&mut self) -> io::Result<Option<String>> {
        if let Some(text) = &self.owned {
            return Ok(Some(text.clone()));
        }
        let Some(offer) = self.selection else {
            return Ok(None);
        };
        self.receive(offer, 1)
    }

    fn set_primary(&mut self, text: String) -> io::Result<()> {
        if self.primary_device == 0 {
            return Ok(());
        }
        if self.primary_source != 0 {
            let old = self.primary_source;
            self.send(Msg::new(old, 1))?; // destroy
        }
        self.primary_source = self.new_id(Obj::PrimarySource);
        let (pm, src, pd, serial) = (
            self.primary_manager,
            self.primary_source,
            self.primary_device,
            self.serial,
        );
        self.send(Msg::new(pm, 0).u(src))?; // create_source
        for mime in TEXT_MIMES {
            self.send(Msg::new(src, 0).s(mime))?;
        }
        self.send(Msg::new(pd, 0).u(src).u(serial))?; // set_selection
        self.primary_owned = Some(text);
        Ok(())
    }

    fn request_primary(&mut self) -> io::Result<Option<String>> {
        if let Some(text) = &self.primary_owned {
            return Ok(Some(text.clone()));
        }
        let Some(offer) = self.primary_selection else {
            return Ok(None);
        };
        self.receive(offer, 0)
    }
}

impl Wl {
    /// Taklifdan matnni olish (`receive` so'rovi `op`), javob alohida oqimda o'qiladi.
    fn receive(&mut self, offer: u32, op: u16) -> io::Result<Option<String>> {
        let Some(mime) = self.offers.get(&offer).and_then(|list| {
            TEXT_MIMES
                .iter()
                .find(|m| list.iter().any(|l| l == *m))
                .copied()
        }) else {
            return Ok(None);
        };
        let (mut rd, wr) = pipe()?;
        self.send(Msg::new(offer, op).s(mime).fd(wr.as_raw_fd()))?; // receive
        drop(wr);
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if rd.read_to_end(&mut bytes).is_ok() {
                let _ = tx.send(String::from_utf8_lossy(&bytes).into_owned());
            }
        });
        self.paste_rx = Some(rx);
        Ok(None)
    }
}

// --- XKB klaviatura xaritasi ------------------------------------------------

/// Kompozitor yuborgan XKB matnidan: tugma kodi → guruhlar → darajalar → keysym.
pub struct Keymap {
    keys: HashMap<u32, Vec<Vec<u32>>>,
}

impl Keymap {
    pub fn parse(text: &str) -> Keymap {
        let mut codes: HashMap<String, u32> = HashMap::new();
        let mut aliases: Vec<(String, String)> = Vec::new();
        let section = |name: &str| -> &str {
            let Some(start) = text.find(name) else {
                return "";
            };
            let body = &text[start..];
            // Bo'lim `};` bilan yopiladi va keyingisi `xkb_` bilan boshlanadi.
            let end = body[1..].find("xkb_").map_or(body.len(), |e| e + 1);
            &body[..end]
        };
        for stmt in section("xkb_keycodes").split(';') {
            let stmt = stmt.trim();
            let Some((lhs, rhs)) = stmt.split_once('=') else {
                continue;
            };
            let lhs = lhs.trim();
            let name = |s: &str| {
                s.trim()
                    .trim_start_matches('<')
                    .trim_end_matches('>')
                    .to_owned()
            };
            if let Some(alias) = lhs.strip_prefix("alias") {
                aliases.push((name(alias), name(rhs)));
            } else if lhs.starts_with('<')
                && let Ok(code) = rhs.trim().parse::<u32>()
            {
                codes.insert(name(lhs), code);
            }
        }
        for (alias, target) in aliases {
            if let Some(&c) = codes.get(&target) {
                codes.entry(alias).or_insert(c);
            }
        }
        let mut keys = HashMap::new();
        let symbols = section("xkb_symbols");
        let mut rest = symbols;
        while let Some(at) = rest.find("key <") {
            rest = &rest[at + 5..];
            let Some(close) = rest.find('>') else { break };
            let name = &rest[..close];
            // Blok: `{ ... };` — ichidagi qavslar muvozanatda.
            let Some(open) = rest.find('{') else { break };
            let mut depth = 0;
            let mut end = open;
            for (i, ch) in rest[open..].char_indices() {
                match ch {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = open + i;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let groups = parse_key_block(&rest[open + 1..end]);
            if let Some(&code) = codes.get(name)
                && !groups.is_empty()
            {
                keys.insert(code, groups);
            }
            rest = &rest[end..];
        }
        Keymap { keys }
    }

    /// `mods`: amaldagi modifikatorlar (Shift=1, Lock=2, Control=4, Mod2=16, Mod5=128).
    pub fn keysym(&self, code: u32, mods: u32, locked: u32, group: u32) -> u32 {
        let Some(groups) = self.keys.get(&code) else {
            return 0;
        };
        let levels = &groups[group as usize % groups.len()];
        let Some(&base) = levels.first() else {
            return 0;
        };
        let shift = mods & 1 != 0;
        let level = if (0xff80..=0xffbd).contains(&base) {
            // Raqamlar paneli: NumLock (Mod2) ikkinchi darajani tanlaydi.
            usize::from((locked & 16 != 0) != shift)
        } else {
            // CapsLock faqat harflarga ta'sir qiladi.
            let letter = crate::x11::keysym_char(base)
                .is_some_and(|c| c.is_alphabetic() && c.to_uppercase().next() != Some(c));
            let upper = shift != (letter && mods & 2 != 0);
            usize::from(upper) + if mods & 128 != 0 { 2 } else { 0 }
        };
        let ks = levels
            .get(level)
            .or_else(|| levels.get(level % 2))
            .or(levels.first())
            .copied()
            .unwrap_or(0);
        if ks == 0 { base } else { ks }
    }
}

/// `key <..> { ... }` ichidan: har bir guruhning keysym'lari.
fn parse_key_block(body: &str) -> Vec<Vec<u32>> {
    let mut groups: Vec<Vec<u32>> = Vec::new();
    let mut implicit = 0usize;
    let bytes = body.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'[' {
            i += 1;
            continue;
        }
        // Ro'yxat qiymat sifatida (`= [` yoki `{ [` yoki `, [`), indeks emas.
        let before = body[..i].trim_end();
        let Some(close) = body[i..].find(']').map(|c| i + c) else {
            break;
        };
        let prev = before.chars().last();
        let group = match prev {
            Some('=') => {
                let lhs = before[..before.len() - 1].trim_end();
                let Some(idx_open) = lhs.rfind('[') else {
                    i = close + 1;
                    continue;
                };
                let ident = lhs[..idx_open].trim_end();
                let ident = ident
                    .rsplit(|c: char| !c.is_alphanumeric() && c != '_')
                    .next()
                    .unwrap_or("");
                if !ident.eq_ignore_ascii_case("symbols") {
                    i = close + 1;
                    continue;
                }
                let idx = lhs[idx_open + 1..].trim_end_matches(']').trim();
                let idx = idx.trim_start_matches("Group").trim_start_matches("group");
                idx.parse::<usize>().unwrap_or(1).saturating_sub(1)
            }
            Some(',') | None => {
                implicit += 1;
                implicit - 1
            }
            _ => {
                i = close + 1;
                continue;
            }
        };
        let list: Vec<u32> = body[i + 1..close]
            .split(',')
            .map(|s| keysym_from_name(s.trim()))
            .collect();
        if groups.len() <= group {
            groups.resize(group + 1, Vec::new());
        }
        groups[group] = list;
        i = close + 1;
    }
    groups
}

/// ASCII tinish belgilari: 0x20..=0x2f, 0x3a..=0x40, 0x5b..=0x60, 0x7b..=0x7e.
const PUNCT: [(&str, u32); 4] = [
    (
        "space exclam quotedbl numbersign dollar percent ampersand apostrophe parenleft parenright asterisk plus comma minus period slash",
        0x20,
    ),
    ("colon semicolon less equal greater question at", 0x3a),
    (
        "bracketleft backslash bracketright asciicircum underscore grave",
        0x5b,
    ),
    ("braceleft bar braceright asciitilde", 0x7b),
];

/// Latin-1: 0xa0..=0xff ketma-ket.
const LATIN1: &str = "nobreakspace exclamdown cent sterling currency yen brokenbar section diaeresis copyright ordfeminine guillemotleft notsign hyphen registered macron degree plusminus twosuperior threesuperior acute mu paragraph periodcentered cedilla onesuperior masculine guillemotright onequarter onehalf threequarters questiondown Agrave Aacute Acircumflex Atilde Adiaeresis Aring AE Ccedilla Egrave Eacute Ecircumflex Ediaeresis Igrave Iacute Icircumflex Idiaeresis ETH Ntilde Ograve Oacute Ocircumflex Otilde Odiaeresis multiply Oslash Ugrave Uacute Ucircumflex Udiaeresis Yacute THORN ssharp agrave aacute acircumflex atilde adiaeresis aring ae ccedilla egrave eacute ecircumflex ediaeresis igrave iacute icircumflex idiaeresis eth ntilde ograve oacute ocircumflex otilde odiaeresis division oslash ugrave uacute ucircumflex udiaeresis yacute thorn ydiaeresis";

/// Kirill (kichik harflar; katta harfli nomlar — `Cyrillic_A` va h.k.).
const CYRILLIC: [(&str, char); 41] = [
    ("a", 'а'),
    ("be", 'б'),
    ("ve", 'в'),
    ("ghe", 'г'),
    ("de", 'д'),
    ("ie", 'е'),
    ("io", 'ё'),
    ("zhe", 'ж'),
    ("ze", 'з'),
    ("i", 'и'),
    ("shorti", 'й'),
    ("ka", 'к'),
    ("el", 'л'),
    ("em", 'м'),
    ("en", 'н'),
    ("o", 'о'),
    ("pe", 'п'),
    ("er", 'р'),
    ("es", 'с'),
    ("te", 'т'),
    ("u", 'у'),
    ("ef", 'ф'),
    ("ha", 'х'),
    ("tse", 'ц'),
    ("che", 'ч'),
    ("sha", 'ш'),
    ("shcha", 'щ'),
    ("hardsign", 'ъ'),
    ("yeru", 'ы'),
    ("softsign", 'ь'),
    ("e", 'э'),
    ("yu", 'ю'),
    ("ya", 'я'),
    // O'zbek va boshqalar.
    ("ka_descender", 'қ'),
    ("ghe_bar", 'ғ'),
    ("ha_descender", 'ҳ'),
    ("u_straight", 'ү'),
    ("en_descender", 'ң'),
    ("shha", 'һ'),
    ("schwa", 'ә'),
    ("o_bar", 'ө'),
];

const NAMED: [(&str, u32); 57] = [
    ("BackSpace", 0xff08),
    ("Tab", 0xff09),
    ("ISO_Left_Tab", 0xfe20),
    ("Return", 0xff0d),
    ("KP_Enter", 0xff8d),
    ("Escape", 0xff1b),
    ("Delete", 0xffff),
    ("Home", 0xff50),
    ("Left", 0xff51),
    ("Up", 0xff52),
    ("Right", 0xff53),
    ("Down", 0xff54),
    ("Prior", 0xff55),
    ("Next", 0xff56),
    ("End", 0xff57),
    ("Insert", 0xff63),
    ("KP_Home", 0xff95),
    ("KP_Left", 0xff96),
    ("KP_Up", 0xff97),
    ("KP_Right", 0xff98),
    ("KP_Down", 0xff99),
    ("KP_Prior", 0xff9a),
    ("KP_Next", 0xff9b),
    ("KP_End", 0xff9c),
    ("KP_Begin", 0xff9d),
    ("KP_Insert", 0xff9e),
    ("KP_Delete", 0xff9f),
    ("KP_Multiply", 0x2a),
    ("KP_Add", 0x2b),
    ("KP_Subtract", 0x2d),
    ("KP_Decimal", 0x2e),
    ("KP_Divide", 0x2f),
    ("KP_Separator", 0x2c),
    ("Shift_L", 0xffe1),
    ("Shift_R", 0xffe2),
    ("Control_L", 0xffe3),
    ("Control_R", 0xffe4),
    ("Caps_Lock", 0xffe5),
    ("Alt_L", 0xffe9),
    ("Alt_R", 0xffea),
    ("Super_L", 0xffeb),
    ("Super_R", 0xffec),
    ("ISO_Level3_Shift", 0xfe03),
    ("quoteright", 0x27),
    ("quoteleft", 0x60),
    ("Byelorussian_shortu", 0x6ae),
    ("Byelorussian_SHORTU", 0x6be),
    ("dead_grave", 0xfe50),
    ("dead_acute", 0xfe51),
    ("dead_circumflex", 0xfe52),
    ("dead_tilde", 0xfe53),
    ("dead_macron", 0xfe54),
    ("dead_breve", 0xfe55),
    ("dead_diaeresis", 0xfe57),
    ("dead_abovering", 0xfe58),
    ("dead_caron", 0xfe5a),
    ("dead_cedilla", 0xfe5b),
];

/// XKB keysym nomi → qiymati (noma'lum bo'lsa 0).
pub fn keysym_from_name(name: &str) -> u32 {
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return crate::x11::char_keysym(c);
    }
    if let Some(hex) = name.strip_prefix("0x") {
        return u32::from_str_radix(hex, 16).unwrap_or(0);
    }
    if let Some(hex) = name.strip_prefix('U')
        && hex.len() >= 4
        && let Ok(u) = u32::from_str_radix(hex, 16)
    {
        return char::from_u32(u).map_or(0, crate::x11::char_keysym);
    }
    if let Some(n) = name.strip_prefix('F')
        && let Ok(d) = n.parse::<u32>()
        && (1..=35).contains(&d)
    {
        return 0xffbd + d;
    }
    if let Some(n) = name.strip_prefix("KP_")
        && let Ok(d) = n.parse::<u32>()
        && d < 10
    {
        return 0x30 + d;
    }
    if let Some(&(_, v)) = NAMED.iter().find(|(n, _)| *n == name) {
        return v;
    }
    for (names, base) in PUNCT {
        if let Some(i) = names.split(' ').position(|n| n == name) {
            return base + i as u32;
        }
    }
    if let Some(i) = LATIN1.split(' ').position(|n| n == name) {
        return 0xa0 + i as u32;
    }
    for prefix in ["Cyrillic_", "Ukrainian_"] {
        if let Some(rest) = name.strip_prefix(prefix) {
            let lower = rest.to_lowercase();
            let upper = rest != lower;
            let ukr = match lower.as_str() {
                "i" if prefix == "Ukrainian_" => Some('і'),
                "yi" => Some('ї'),
                "ie" if prefix == "Ukrainian_" => Some('є'),
                "ghe_with_upturn" => Some('ґ'),
                _ => None,
            };
            let found = ukr.or_else(|| CYRILLIC.iter().find(|(n, _)| *n == lower).map(|(_, c)| *c));
            if let Some(c) = found {
                let c = if upper {
                    c.to_uppercase().next().unwrap_or(c)
                } else {
                    c
                };
                return crate::x11::char_keysym(c);
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: &str = r#"xkb_keymap {
xkb_keycodes "(unnamed)" {
	minimum = 8;
	maximum = 255;
	<ESC>                = 9;
	<AE01>               = 10;
	<AC01>               = 38;
	<AC02>               = 39;
	<LFSH>               = 50;
	<KP7>                = 79;
	alias <AC12>         = <AC02>;
};
xkb_types "(unnamed)" {
	type "ALPHABETIC" { modifiers= Shift+Lock; map[Shift]= 2; };
};
xkb_compat "(unnamed)" { interpret Shift_L { action= SetMods(modifiers=Shift); }; };
xkb_symbols "(unnamed)" {
	name[group1]="English (US)";
	key <ESC>                {	[          Escape ] };
	key <AE01>               {	[               1,          exclam ] };
	key <AC01>               {
		type[group1]= "ALPHABETIC",
		type[group2]= "ALPHABETIC",
		symbols[Group1]= [               a,               A ],
		symbols[Group2]= [     Cyrillic_ef,     Cyrillic_EF ]
	};
	key <AC02>               {	type= "FOUR_LEVEL", symbols[1]= [ s, S, ssharp, U1E9E ], actions[1]= [ NoAction(), NoAction() ] };
	key <LFSH>               {	[         Shift_L ] };
	key <KP7>                {	[         KP_Home,            KP_7 ] };
	modifier_map Shift { <LFSH> };
};
};"#;

    #[test]
    fn keymap_levels_groups_and_caps() {
        let m = Keymap::parse(MAP);
        assert_eq!(m.keysym(9, 0, 0, 0), 0xff1b);
        assert_eq!(m.keysym(10, 0, 0, 0), u32::from('1'));
        assert_eq!(m.keysym(10, 1, 0, 0), u32::from('!'));
        assert_eq!(m.keysym(38, 0, 0, 0), u32::from('a'));
        assert_eq!(m.keysym(38, 1, 0, 0), u32::from('A'));
        // CapsLock harfni katta qiladi, Shift+CapsLock — kichik.
        assert_eq!(m.keysym(38, 2, 2, 0), u32::from('A'));
        assert_eq!(m.keysym(38, 3, 2, 0), u32::from('a'));
        // Ikkinchi guruh: kirill.
        assert_eq!(crate::x11::keysym_char(m.keysym(38, 0, 0, 1)), Some('ф'));
        assert_eq!(crate::x11::keysym_char(m.keysym(38, 1, 0, 1)), Some('Ф'));
        // AltGr (Mod5) — uchinchi daraja; actions ro'yxati e'tiborsiz.
        assert_eq!(m.keysym(39, 128, 0, 0), 0xdf);
        assert_eq!(crate::x11::keysym_char(m.keysym(39, 129, 0, 0)), Some('ẞ'));
        // CapsLock raqamga ta'sir qilmaydi; NumLock raqamlar panelini yoqadi.
        assert_eq!(m.keysym(10, 2, 2, 0), u32::from('1'));
        assert_eq!(m.keysym(79, 0, 0, 0), 0xff95);
        assert_eq!(m.keysym(79, 16, 16, 0), u32::from('7'));
        assert_eq!(m.keysym(50, 0, 0, 0), 0xffe1);
    }

    #[test]
    fn keysym_names() {
        assert_eq!(keysym_from_name("a"), 0x61);
        assert_eq!(keysym_from_name("Return"), 0xff0d);
        assert_eq!(keysym_from_name("slash"), u32::from('/'));
        assert_eq!(keysym_from_name("at"), u32::from('@'));
        assert_eq!(keysym_from_name("asciitilde"), u32::from('~'));
        assert_eq!(keysym_from_name("odiaeresis"), 0xf6);
        assert_eq!(keysym_from_name("U2019"), 0x0100_2019);
        assert_eq!(keysym_from_name("dead_acute"), 0xfe51);
        assert_eq!(keysym_from_name("F5"), 0xffc2);
        let ch = |n| crate::x11::keysym_char(keysym_from_name(n));
        assert_eq!(ch("Cyrillic_ka_descender"), Some('қ'));
        assert_eq!(ch("Cyrillic_GHE_BAR"), Some('Ғ'));
        assert_eq!(ch("Cyrillic_SHCHA"), Some('Щ'));
        assert_eq!(ch("Cyrillic_shorti"), Some('й'));
        assert_eq!(ch("Byelorussian_shortu"), Some('ў'));
        assert_eq!(ch("Ukrainian_I"), Some('І'));
        assert_eq!(keysym_from_name("NoSymbol"), 0);
    }
}
