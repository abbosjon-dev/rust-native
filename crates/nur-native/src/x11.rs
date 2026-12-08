//! # X11: Xlib'siz, to'g'ridan-to'g'ri protokol bilan oyna
//!
//! Faqat kerakli so'rovlar: ulanish (MIT-MAGIC-COOKIE bilan), `CreateWindow`,
//! oyna nomi, `WM_DELETE_WINDOW`, `CreateGC`, `PutImage` (rasmni bo'laklab),
//! `GetKeyboardMapping`, `CLIPBOARD` (nusxalash/qo'yish) va voqealarni o'qish.
//! Hammasi `std::os::unix::net` ustida.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

pub struct Conn {
    sock: UnixStream,
    buf: Vec<u8>,
    id_base: u32,
    id_next: u32,
    pub root: u32,
    pub depth: u8,
    max_request: usize,
    min_keycode: u8,
    max_keycode: u8,
    keysyms_per: usize,
    keymap: Vec<u32>,
    pub window: u32,
    gc: u32,
    wm_protocols: u32,
    wm_delete: u32,
    /// Javob kutilayotganda kelgan voqealar (keyin `poll` qayta ishlaydi).
    held: Vec<Vec<u8>>,
    clipboard: u32,
    utf8: u32,
    net_name: u32,
    /// Oxirgi tugma bosilgandagi modifikatorlar (Shift=1, Control=4).
    pub button_state: u16,
    /// Aniqlangan ekran zichligi (`Xft.dpi`) — birinchi `poll` da `Scale` bo'lib chiqadi.
    pub density: Option<f32>,
    targets: u32,
    paste_prop: u32,
    /// Bufer bizda bo'lsa — uning matni.
    owned: Option<String>,
    /// PRIMARY (belgilangan matn) bizda bo'lsa — uning matni.
    primary: Option<String>,
    /// `cursor` shrifti va yaratilgan kursorlar (shrift belgisi → id).
    cursor_font: u32,
    cursors: std::collections::HashMap<u16, u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum XEvent {
    Expose,
    Resize(u16, u16),
    Motion(i16, i16),
    Press(u8, i16, i16),
    Release(u8, i16, i16),
    Key {
        keysym: u32,
        state: u16,
    },
    Leave,
    Close,
    /// Tizim buferidan olingan matn (`request_paste` javobi).
    Paste(String),
}

/// Ko'p ishlatiladigan oldindan belgilangan atomlar.
const ATOM_PRIMARY: u32 = 1;
const ATOM_ATOM: u32 = 4;
const ATOM_STRING: u32 = 31;

fn pad4(n: usize) -> usize {
    (4 - n % 4) % 4
}

/// `~/.Xauthority` dan shu displey uchun cookie.
fn cookie(display: &str) -> Option<Vec<u8>> {
    let path = std::env::var("XAUTHORITY").ok().or_else(|| {
        std::env::var("HOME")
            .ok()
            .map(|h| format!("{h}/.Xauthority"))
    })?;
    let data = std::fs::read(path).ok()?;
    let mut i = 0;
    let field = |i: &mut usize| -> Option<Vec<u8>> {
        let len = u16::from_be_bytes([*data.get(*i)?, *data.get(*i + 1)?]) as usize;
        let v = data.get(*i + 2..*i + 2 + len)?.to_vec();
        *i += 2 + len;
        Some(v)
    };
    while i + 2 <= data.len() {
        i += 2; // family
        let _addr = field(&mut i)?;
        let num = field(&mut i)?;
        let name = field(&mut i)?;
        let value = field(&mut i)?;
        if name == b"MIT-MAGIC-COOKIE-1" && (num.is_empty() || num == display.as_bytes()) {
            return Some(value);
        }
    }
    None
}

impl Conn {
    /// Oyna nomi: `_NET_WM_NAME` (UTF-8) va eski `WM_NAME` (Latin-1).
    /// Ish stoli shrift zichligi: ildiz oynadagi `RESOURCE_MANAGER` dan `Xft.dpi`
    /// (96 — 1×, 192 — 2×). Yo'q bo'lsa — `None`.
    pub fn xft_dpi(&mut self) -> io::Result<Option<f32>> {
        // GetProperty(root, RESOURCE_MANAGER=23, STRING=31).
        let mut r = vec![20, 0];
        r.extend_from_slice(&6u16.to_le_bytes());
        r.extend_from_slice(&self.root.to_le_bytes());
        r.extend_from_slice(&23u32.to_le_bytes());
        r.extend_from_slice(&ATOM_STRING.to_le_bytes());
        r.extend_from_slice(&0u32.to_le_bytes());
        r.extend_from_slice(&(1u32 << 16).to_le_bytes());
        self.sock.write_all(&r)?;
        let reply = self.reply()?;
        let n = u32::from_le_bytes([reply[16], reply[17], reply[18], reply[19]]) as usize;
        let text = String::from_utf8_lossy(reply.get(32..32 + n).unwrap_or(&[])).into_owned();
        Ok(parse_xft_dpi(&text))
    }

    /// `_NET_WM_ICON`: bir nechta o'lchamdagi ARGB ikonkalar (vazifalar paneli,
    /// Alt+Tab). So'rov chegarasiga sig'maganlari tashlanadi.
    pub fn set_icon(&mut self, sizes: &[(usize, Vec<u32>)]) -> io::Result<()> {
        let mut data: Vec<u32> = Vec::new();
        for (n, px) in sizes {
            if (data.len() + 2 + px.len()) * 4 + 64 > self.max_request {
                break;
            }
            data.push(*n as u32);
            data.push(*n as u32);
            data.extend_from_slice(px);
        }
        if data.is_empty() {
            return Ok(());
        }
        let atom = self.intern("_NET_WM_ICON")?;
        let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_le_bytes()).collect();
        // CARDINAL = 6.
        self.set_property(atom, 6, 32, &bytes)
    }

    /// Eng kichik oyna o'lchami: WM_NORMAL_HINTS (WM_SIZE_HINTS, 18 × CARD32),
    /// flags = PMinSize (16), min_w, min_h.
    pub fn set_min_size(&mut self, min: u16) -> io::Result<()> {
        let mut hints = [0u32; 18];
        hints[0] = 16;
        hints[5] = u32::from(min);
        hints[6] = u32::from(min);
        let bytes: Vec<u8> = hints.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.set_property(40, 41, 32, &bytes)
    }

    /// Oyna o'lchamini o'zgartiradi (ConfigureWindow: width, height).
    pub fn resize(&mut self, w: u16, h: u16) -> io::Result<()> {
        let mut r = vec![12, 0];
        r.extend_from_slice(&5u16.to_le_bytes());
        r.extend_from_slice(&self.window.to_le_bytes());
        r.extend_from_slice(&(4u16 | 8).to_le_bytes());
        r.extend_from_slice(&[0, 0]);
        r.extend_from_slice(&u32::from(w).to_le_bytes());
        r.extend_from_slice(&u32::from(h).to_le_bytes());
        self.sock.write_all(&r)
    }

    /// `_NET_WM_STATE_FULLSCREEN`ni almashtirish so'rovi oyna boshqaruvchisiga
    /// (EWMH ClientMessage, ildiz oynaga SendEvent).
    pub fn toggle_fullscreen(&mut self) -> io::Result<()> {
        let full = self.intern("_NET_WM_STATE_FULLSCREEN")?;
        self.wm_state(2, full, 0)
    }

    /// Oyna boshqaruvchisidan kattalashtirishni so'raydi (EWMH, ikkala o'q).
    pub fn set_maximized(&mut self) -> io::Result<()> {
        let v = self.intern("_NET_WM_STATE_MAXIMIZED_VERT")?;
        let h = self.intern("_NET_WM_STATE_MAXIMIZED_HORZ")?;
        self.wm_state(1, v, h)
    }

    /// `_NET_WM_STATE`da kattalashtirish yoki to'liq ekran bormi.
    pub fn maximized(&mut self) -> io::Result<bool> {
        let state = self.intern("_NET_WM_STATE")?;
        let v = self.intern("_NET_WM_STATE_MAXIMIZED_VERT")?;
        let full = self.intern("_NET_WM_STATE_FULLSCREEN")?;
        // GetProperty(delete=0, ATOM).
        let mut r = vec![20, 0];
        r.extend_from_slice(&6u16.to_le_bytes());
        r.extend_from_slice(&self.window.to_le_bytes());
        r.extend_from_slice(&state.to_le_bytes());
        r.extend_from_slice(&ATOM_ATOM.to_le_bytes());
        r.extend_from_slice(&0u32.to_le_bytes());
        r.extend_from_slice(&64u32.to_le_bytes());
        self.sock.write_all(&r)?;
        let reply = self.reply()?;
        let n = u32::from_le_bytes([reply[16], reply[17], reply[18], reply[19]]) as usize;
        Ok(reply
            .get(32..32 + 4 * n)
            .unwrap_or(&[])
            .chunks_exact(4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .any(|a| a == v || a == full))
    }

    /// `_NET_WM_STATE` ClientMessage (EWMH): `action` 0 — olib tashlash, 1 — qo'shish,
    /// 2 — almashtirish; ildiz oynaga SendEvent orqali.
    fn wm_state(&mut self, action: u32, a: u32, b: u32) -> io::Result<()> {
        let state = self.intern("_NET_WM_STATE")?;
        let mut r = vec![25, 0];
        r.extend_from_slice(&11u16.to_le_bytes());
        r.extend_from_slice(&self.root.to_le_bytes());
        // SubstructureNotify | SubstructureRedirect.
        r.extend_from_slice(&0x0018_0000u32.to_le_bytes());
        let mut ev = vec![33, 32, 0, 0];
        ev.extend_from_slice(&self.window.to_le_bytes());
        ev.extend_from_slice(&state.to_le_bytes());
        // 1 — so'rov oddiy dasturdan.
        for v in [action, a, b, 1, 0] {
            ev.extend_from_slice(&v.to_le_bytes());
        }
        r.extend_from_slice(&ev);
        self.sock.write_all(&r)
    }

    pub fn set_title(&mut self, title: &str) -> io::Result<()> {
        let latin: Vec<u8> = title
            .chars()
            .map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?'))
            .collect();
        self.set_property(39, 31, 8, &latin)?;
        self.set_property(self.net_name, self.utf8, 8, title.as_bytes())?;
        self.sock.flush()
    }

    /// `min` — oynaning eng kichik tomoni (fizik px, WM_NORMAL_HINTS).
    pub fn connect(title: &str, w: u16, h: u16, min: u16) -> io::Result<Conn> {
        let display =
            std::env::var("DISPLAY").map_err(|_| io::Error::other("DISPLAY o'rnatilmagan"))?;
        let num = display
            .rsplit(':')
            .next()
            .and_then(|d| d.split('.').next())
            .unwrap_or("0")
            .to_owned();
        let mut sock = UnixStream::connect(format!("/tmp/.X11-unix/X{num}"))?;
        // Ulanish so'rovi: 'l' — little-endian, protokol 11.0.
        let auth = cookie(&num);
        let (name, data): (&[u8], &[u8]) = match &auth {
            Some(c) => (b"MIT-MAGIC-COOKIE-1", c),
            None => (b"", b""),
        };
        let mut req = vec![b'l', 0, 11, 0, 0, 0];
        req.extend_from_slice(&(name.len() as u16).to_le_bytes());
        req.extend_from_slice(&(data.len() as u16).to_le_bytes());
        req.extend_from_slice(&[0, 0]);
        req.extend_from_slice(name);
        req.extend(std::iter::repeat_n(0, pad4(name.len())));
        req.extend_from_slice(data);
        req.extend(std::iter::repeat_n(0, pad4(data.len())));
        sock.write_all(&req)?;
        let mut head = [0u8; 8];
        sock.read_exact(&mut head)?;
        let extra = u16::from_le_bytes([head[6], head[7]]) as usize * 4;
        let mut body = vec![0u8; extra];
        sock.read_exact(&mut body)?;
        if head[0] != 1 {
            let reason =
                String::from_utf8_lossy(&body[..(head[1] as usize).min(body.len())]).into_owned();
            return Err(io::Error::other(format!(
                "X11 ulanish rad etildi: {reason}"
            )));
        }
        let u32_at =
            |o: usize| u32::from_le_bytes([body[o], body[o + 1], body[o + 2], body[o + 3]]);
        let u16_at = |o: usize| u16::from_le_bytes([body[o], body[o + 1]]);
        let id_base = u32_at(4);
        let vendor_len = u16_at(16) as usize;
        let max_request = u16_at(18) as usize * 4;
        let formats = body[21] as usize;
        let min_keycode = body[26];
        let max_keycode = body[27];
        let screen = 32 + vendor_len + pad4(vendor_len) + 8 * formats;
        let root = u32_at(screen);
        let white = u32_at(screen + 8);
        let depth = body[screen + 38];

        let mut c = Conn {
            sock,
            buf: Vec::new(),
            id_base,
            id_next: 1,
            root,
            depth,
            max_request,
            min_keycode,
            max_keycode,
            keysyms_per: 0,
            keymap: Vec::new(),
            window: 0,
            gc: 0,
            wm_protocols: 0,
            wm_delete: 0,
            held: Vec::new(),
            clipboard: 0,
            utf8: 0,
            net_name: 0,
            button_state: 0,
            density: None,
            targets: 0,
            cursor_font: 0,
            cursors: std::collections::HashMap::new(),
            paste_prop: 0,
            owned: None,
            primary: None,
        };
        c.window = c.new_id();
        // CreateWindow: fon oq, voqealar: tugma, ko'rsatkich, klaviatura, Expose, o'lcham.
        let mask: u32 = 0x1 | 0x4 | 0x8 | 0x20 | 0x40 | 0x8000 | 0x20000;
        let mut r = Vec::new();
        r.extend_from_slice(&[1, 0]);
        r.extend_from_slice(&10u16.to_le_bytes());
        r.extend_from_slice(&c.window.to_le_bytes());
        r.extend_from_slice(&root.to_le_bytes());
        r.extend_from_slice(&[0, 0, 0, 0]); // x, y
        r.extend_from_slice(&w.to_le_bytes());
        r.extend_from_slice(&h.to_le_bytes());
        r.extend_from_slice(&0u16.to_le_bytes()); // chegara
        r.extend_from_slice(&1u16.to_le_bytes()); // InputOutput
        r.extend_from_slice(&0u32.to_le_bytes()); // CopyFromParent visual
        r.extend_from_slice(&(0x2u32 | 0x800).to_le_bytes());
        r.extend_from_slice(&white.to_le_bytes());
        r.extend_from_slice(&mask.to_le_bytes());
        c.sock.write_all(&r)?;

        c.wm_protocols = c.intern("WM_PROTOCOLS")?;
        c.wm_delete = c.intern("WM_DELETE_WINDOW")?;
        let net_name = c.intern("_NET_WM_NAME")?;
        let utf8 = c.intern("UTF8_STRING")?;
        c.set_property(c.wm_protocols, 4, 32, &c.wm_delete.to_le_bytes())?;
        c.set_property(39, 31, 8, title.as_bytes())?; // WM_NAME, STRING
        c.set_property(net_name, utf8, 8, title.as_bytes())?;
        c.set_min_size(min)?;
        c.utf8 = utf8;
        c.net_name = net_name;
        c.clipboard = c.intern("CLIPBOARD")?;
        c.targets = c.intern("TARGETS")?;
        c.paste_prop = c.intern("NUR_PASTE")?;

        c.gc = c.new_id();
        let mut r = vec![55, 0];
        r.extend_from_slice(&4u16.to_le_bytes());
        r.extend_from_slice(&c.gc.to_le_bytes());
        r.extend_from_slice(&c.window.to_le_bytes());
        r.extend_from_slice(&0u32.to_le_bytes());
        c.sock.write_all(&r)?;

        c.load_keymap()?;

        c.sock.write_all(&{
            let mut r = vec![8, 0];
            r.extend_from_slice(&2u16.to_le_bytes());
            r.extend_from_slice(&c.window.to_le_bytes());
            r
        })?; // MapWindow
        Ok(c)
    }

    fn new_id(&mut self) -> u32 {
        let id = self.id_base | self.id_next;
        self.id_next += 1;
        id
    }

    fn intern(&mut self, name: &str) -> io::Result<u32> {
        let mut r = vec![16, 0];
        r.extend_from_slice(&((8 + name.len() + pad4(name.len())) as u16 / 4).to_le_bytes());
        r.extend_from_slice(&(name.len() as u16).to_le_bytes());
        r.extend_from_slice(&[0, 0]);
        r.extend_from_slice(name.as_bytes());
        r.extend(std::iter::repeat_n(0, pad4(name.len())));
        self.sock.write_all(&r)?;
        let reply = self.reply()?;
        Ok(u32::from_le_bytes([
            reply[8], reply[9], reply[10], reply[11],
        ]))
    }

    fn set_property(&mut self, prop: u32, ty: u32, format: u8, data: &[u8]) -> io::Result<()> {
        self.change_property(self.window, prop, ty, format, data)
    }

    fn change_property(
        &mut self,
        window: u32,
        prop: u32,
        ty: u32,
        format: u8,
        data: &[u8],
    ) -> io::Result<()> {
        let mut r = vec![18, 0];
        let len = 6 + (data.len() + pad4(data.len())) / 4;
        r.extend_from_slice(&(len as u16).to_le_bytes());
        r.extend_from_slice(&window.to_le_bytes());
        r.extend_from_slice(&prop.to_le_bytes());
        r.extend_from_slice(&ty.to_le_bytes());
        r.extend_from_slice(&[format, 0, 0, 0]);
        r.extend_from_slice(&((data.len() / (format as usize / 8)) as u32).to_le_bytes());
        r.extend_from_slice(data);
        r.extend(std::iter::repeat_n(0, pad4(data.len())));
        self.sock.write_all(&r)
    }

    /// Kursor shakli: X serverning standart `cursor` shriftidan (libXcursor'siz).
    pub fn set_cursor(&mut self, shape: crate::style::Cursor) -> io::Result<()> {
        use crate::style::Cursor as C;
        // X11/cursorfont.h belgilari.
        let glyph: u16 = match shape {
            C::Auto | C::Default => 68,  // left_ptr
            C::Pointer => 60,            // hand2
            C::Text => 152,              // xterm
            C::Grab => 58,               // hand1
            C::Grabbing | C::Move => 52, // fleur
            C::NotAllowed => 24,         // circle
            C::EwResize => 108,          // sb_h_double_arrow
            C::NsResize => 116,          // sb_v_double_arrow
            C::NwseResize => 14,         // bottom_right_corner
            C::NeswResize => 12,         // bottom_left_corner
        };
        if self.cursor_font == 0 {
            self.cursor_font = self.new_id();
            let name = b"cursor";
            let mut r = vec![45, 0];
            r.extend_from_slice(&((3 + (name.len() + pad4(name.len())) / 4) as u16).to_le_bytes());
            r.extend_from_slice(&self.cursor_font.to_le_bytes());
            r.extend_from_slice(&(name.len() as u16).to_le_bytes());
            r.extend_from_slice(&[0, 0]);
            r.extend_from_slice(name);
            r.extend(std::iter::repeat_n(0, pad4(name.len())));
            self.sock.write_all(&r)?;
        }
        let cursor = match self.cursors.get(&glyph) {
            Some(&c) => c,
            None => {
                let c = self.new_id();
                let f = self.cursor_font;
                let mut r = vec![94, 0, 8, 0];
                for v in [c, f, f] {
                    r.extend_from_slice(&v.to_le_bytes());
                }
                // Belgi va uning niqobi (keyingi belgi); qora ustida oq hoshiya.
                for v in [glyph, glyph + 1, 0, 0, 0, 0xFFFF, 0xFFFF, 0xFFFF] {
                    r.extend_from_slice(&v.to_le_bytes());
                }
                self.sock.write_all(&r)?;
                self.cursors.insert(glyph, c);
                c
            }
        };
        // ChangeWindowAttributes: CWCursor.
        let mut r = vec![2, 0, 4, 0];
        for v in [self.window, 0x4000, cursor] {
            r.extend_from_slice(&v.to_le_bytes());
        }
        self.sock.write_all(&r)
    }

    /// Navbatdagi javobni kutadi (oraliqdagi voqealar buferda qoladi).
    fn reply(&mut self) -> io::Result<Vec<u8>> {
        self.sock.set_read_timeout(None)?;
        loop {
            while self.buf.len() < 32 {
                self.fill()?;
            }
            match self.buf[0] {
                0 => {
                    let code = self.buf[1];
                    self.buf.drain(..32);
                    return Err(io::Error::other(format!("X11 xatosi: {code}")));
                }
                1 => {
                    let extra =
                        u32::from_le_bytes([self.buf[4], self.buf[5], self.buf[6], self.buf[7]])
                            as usize
                            * 4;
                    while self.buf.len() < 32 + extra {
                        self.fill()?;
                    }
                    return Ok(self.buf.drain(..32 + extra).collect());
                }
                _ => {
                    // Voqea: keyin `poll` qayta ishlaydi.
                    let e = self.buf.drain(..32).collect();
                    self.held.push(e);
                }
            }
        }
    }

    fn fill(&mut self) -> io::Result<usize> {
        let mut tmp = [0u8; 4096];
        let n = loop {
            match self.sock.read(&mut tmp) {
                // Signal uzib qo'ygan bo'lsa — qaytadan.
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                r => break r?,
            }
        };
        if n == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "X server ulanishni yopdi",
            ));
        }
        self.buf.extend_from_slice(&tmp[..n]);
        Ok(n)
    }

    /// Rasmni oynaga chiqaradi (`px` — 0x00RRGGBB). So'rov chegarasi uchun bo'laklab.
    pub fn put_image(&mut self, w: usize, h: usize, px: &[u32]) -> io::Result<()> {
        self.put_region(w, px, (0, 0, w, h))
    }

    /// Rasmning faqat bir qismini (`x, y, w, h`) yuboradi; `stride` — butun rasm kengligi.
    pub fn put_region(
        &mut self,
        stride: usize,
        px: &[u32],
        (x0, y0, w, h): (usize, usize, usize, usize),
    ) -> io::Result<()> {
        if w == 0 || h == 0 {
            return Ok(());
        }
        let row_bytes = w * 4;
        let rows_per = ((self.max_request - 24) / row_bytes).max(1);
        let mut out = Vec::with_capacity(self.max_request);
        let mut y = 0;
        while y < h {
            let rows = rows_per.min(h - y);
            let data_len = rows * row_bytes;
            out.clear();
            out.extend_from_slice(&[72, 2]); // PutImage, ZPixmap
            out.extend_from_slice(&((6 + data_len / 4) as u16).to_le_bytes());
            out.extend_from_slice(&self.window.to_le_bytes());
            out.extend_from_slice(&self.gc.to_le_bytes());
            out.extend_from_slice(&(w as u16).to_le_bytes());
            out.extend_from_slice(&(rows as u16).to_le_bytes());
            out.extend_from_slice(&(x0 as i16).to_le_bytes());
            out.extend_from_slice(&((y0 + y) as i16).to_le_bytes());
            out.extend_from_slice(&[0, self.depth, 0, 0]);
            for row in y0 + y..y0 + y + rows {
                for p in &px[row * stride + x0..row * stride + x0 + w] {
                    out.extend_from_slice(&p.to_le_bytes());
                }
            }
            self.sock.write_all(&out)?;
            y += rows;
        }
        Ok(())
    }

    /// Voqealarni o'qiydi; `timeout` ichida hech narsa kelmasa — bo'sh ro'yxat.
    pub fn poll(&mut self, timeout: Duration) -> io::Result<Vec<XEvent>> {
        if self.buf.len() < 32 {
            self.sock
                .set_read_timeout(Some(timeout.max(Duration::from_millis(1))))?;
            match self.fill() {
                Ok(_) => {}
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) => {}
                Err(e) => return Err(e),
            }
        }
        // Qolganini kutmasdan o'qib olamiz.
        self.sock.set_nonblocking(true)?;
        loop {
            match self.fill() {
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => {
                    self.sock.set_nonblocking(false)?;
                    return Err(e);
                }
            }
        }
        self.sock.set_nonblocking(false)?;
        let mut events = Vec::new();
        loop {
            let mut raw = std::mem::take(&mut self.held);
            while self.buf.len() >= 32 {
                if self.buf[0] == 1 {
                    // Kutilmagan javob: tashlab yuboramiz.
                    let extra =
                        u32::from_le_bytes([self.buf[4], self.buf[5], self.buf[6], self.buf[7]])
                            as usize
                            * 4;
                    if self.buf.len() < 32 + extra {
                        break;
                    }
                    self.buf.drain(..32 + extra);
                    continue;
                }
                raw.push(self.buf.drain(..32).collect());
            }
            if raw.is_empty() {
                break;
            }
            for e in raw {
                self.event(&e, &mut events)?;
            }
        }
        Ok(events)
    }

    fn event(&mut self, e: &[u8], events: &mut Vec<XEvent>) -> io::Result<()> {
        let i16_at = |o: usize| i16::from_le_bytes([e[o], e[o + 1]]);
        let u16_at = |o: usize| u16::from_le_bytes([e[o], e[o + 1]]);
        let u32_at = |o: usize| u32::from_le_bytes([e[o], e[o + 1], e[o + 2], e[o + 3]]);
        match e[0] & 0x7f {
            0 => eprintln!("nur-native: X11 xatosi {} (so'rov {})", e[1], e[10]),
            2 => {
                let state = u16_at(28);
                events.push(XEvent::Key {
                    keysym: self.keysym(e[1], state),
                    state,
                });
            }
            4 => {
                self.button_state = u16_at(28);
                events.push(XEvent::Press(e[1], i16_at(24), i16_at(26)));
            }
            5 => events.push(XEvent::Release(e[1], i16_at(24), i16_at(26))),
            6 => events.push(XEvent::Motion(i16_at(24), i16_at(26))),
            8 => events.push(XEvent::Leave),
            12 => events.push(XEvent::Expose),
            // MappingNotify (Keyboard): tartib o'zgardi (setxkbmap, xdotool) — qayta o'qiymiz.
            34 if e[4] == 1 => self.load_keymap()?,
            22 => events.push(XEvent::Resize(u16_at(20), u16_at(22))),
            // SelectionClear: bufer boshqa dasturga o'tdi.
            29 if u32_at(12) == self.clipboard => self.owned = None,
            29 if u32_at(12) == ATOM_PRIMARY => self.primary = None,
            // SelectionRequest: boshqa dastur bizdagi matnni so'rayapti.
            30 => {
                let (time, requestor, selection, target, prop) =
                    (u32_at(4), u32_at(12), u32_at(16), u32_at(20), u32_at(24));
                let prop = if prop == 0 { target } else { prop };
                let owned = if selection == self.clipboard {
                    &self.owned
                } else if selection == ATOM_PRIMARY {
                    &self.primary
                } else {
                    &None
                };
                let answered = match owned {
                    Some(text) => {
                        if target == self.targets {
                            let list: Vec<u8> = [self.targets, self.utf8, ATOM_STRING]
                                .iter()
                                .flat_map(|a| a.to_le_bytes())
                                .collect();
                            self.change_property(requestor, prop, ATOM_ATOM, 32, &list)?;
                            true
                        } else if target == self.utf8 || target == ATOM_STRING {
                            // So'rov chegarasidan oshmasin (katta matn INCR talab qiladi).
                            let mut end = text.len().min(self.max_request - 64);
                            while !text.is_char_boundary(end) {
                                end -= 1;
                            }
                            let bytes = text.as_bytes()[..end].to_vec();
                            self.change_property(requestor, prop, target, 8, &bytes)?;
                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                };
                // SelectionNotify'ni so'ragan dasturga yuboramiz (SendEvent).
                let mut r = vec![25, 0];
                r.extend_from_slice(&11u16.to_le_bytes());
                r.extend_from_slice(&requestor.to_le_bytes());
                r.extend_from_slice(&0u32.to_le_bytes());
                let mut ev = vec![31, 0, 0, 0];
                for v in [
                    time,
                    requestor,
                    selection,
                    target,
                    if answered { prop } else { 0 },
                ] {
                    ev.extend_from_slice(&v.to_le_bytes());
                }
                ev.resize(32, 0);
                r.extend_from_slice(&ev);
                self.sock.write_all(&r)?;
            }
            // SelectionNotify: `request_paste` javobi tayyor.
            31 => {
                let prop = u32_at(20);
                if prop != 0 {
                    // GetProperty (delete=1): matnni o'qib, xususiyatni o'chiramiz.
                    let mut r = vec![20, 1];
                    r.extend_from_slice(&6u16.to_le_bytes());
                    r.extend_from_slice(&self.window.to_le_bytes());
                    r.extend_from_slice(&prop.to_le_bytes());
                    r.extend_from_slice(&0u32.to_le_bytes()); // AnyPropertyType
                    r.extend_from_slice(&0u32.to_le_bytes());
                    r.extend_from_slice(&(1u32 << 20).to_le_bytes());
                    self.sock.write_all(&r)?;
                    let reply = self.reply()?;
                    let ty = u32::from_le_bytes([reply[8], reply[9], reply[10], reply[11]]);
                    let n =
                        u32::from_le_bytes([reply[16], reply[17], reply[18], reply[19]]) as usize;
                    if reply[1] == 8 && (ty == self.utf8 || ty == ATOM_STRING) {
                        let data = &reply[32..32 + n.min(reply.len() - 32)];
                        let text = if ty == self.utf8 {
                            String::from_utf8_lossy(data).into_owned()
                        } else {
                            // STRING — Latin-1.
                            data.iter().map(|&b| char::from(b)).collect()
                        };
                        events.push(XEvent::Paste(text));
                    }
                }
            }
            33 if u32_at(12) == self.wm_delete => events.push(XEvent::Close),
            _ => {}
        }
        Ok(())
    }

    /// Matnni tizim buferiga qo'yadi (`CLIPBOARD` egasi bo'lamiz).
    pub fn set_clipboard(&mut self, text: String) -> io::Result<()> {
        self.own(self.clipboard)?;
        self.owned = Some(text);
        Ok(())
    }

    /// Belgilangan matn: `PRIMARY` egasi bo'lamiz.
    pub fn set_primary(&mut self, text: String) -> io::Result<()> {
        self.own(ATOM_PRIMARY)?;
        self.primary = Some(text);
        Ok(())
    }

    /// SetSelectionOwner.
    fn own(&mut self, selection: u32) -> io::Result<()> {
        let mut r = vec![22, 0];
        r.extend_from_slice(&4u16.to_le_bytes());
        r.extend_from_slice(&self.window.to_le_bytes());
        r.extend_from_slice(&selection.to_le_bytes());
        r.extend_from_slice(&0u32.to_le_bytes()); // CurrentTime
        self.sock.write_all(&r)
    }

    /// Bufer bizda bo'lsa — matni darhol; aks holda so'rov yuboriladi va javob
    /// keyinroq [`XEvent::Paste`] bo'lib keladi.
    pub fn request_paste(&mut self) -> io::Result<Option<String>> {
        if let Some(text) = &self.owned {
            return Ok(Some(text.clone()));
        }
        self.convert(self.clipboard)
    }

    /// `request_paste` kabi, lekin `PRIMARY` uchun.
    pub fn request_primary(&mut self) -> io::Result<Option<String>> {
        if let Some(text) = &self.primary {
            return Ok(Some(text.clone()));
        }
        self.convert(ATOM_PRIMARY)
    }

    /// ConvertSelection: matnni bizning xususiyatimizga so'raymiz.
    fn convert(&mut self, selection: u32) -> io::Result<Option<String>> {
        let mut r = vec![24, 0];
        r.extend_from_slice(&6u16.to_le_bytes());
        r.extend_from_slice(&self.window.to_le_bytes());
        r.extend_from_slice(&selection.to_le_bytes());
        r.extend_from_slice(&self.utf8.to_le_bytes());
        r.extend_from_slice(&self.paste_prop.to_le_bytes());
        r.extend_from_slice(&0u32.to_le_bytes());
        self.sock.write_all(&r)?;
        Ok(None)
    }

    /// Klaviatura xaritasi: keycode → keysym'lar (boshida va MappingNotify'da).
    fn load_keymap(&mut self) -> io::Result<()> {
        let count = self.max_keycode - self.min_keycode + 1;
        let mut r = vec![101, 0];
        r.extend_from_slice(&2u16.to_le_bytes());
        r.extend_from_slice(&[self.min_keycode, count, 0, 0]);
        self.sock.write_all(&r)?;
        let reply = self.reply()?;
        self.keysyms_per = reply[1] as usize;
        self.keymap = reply[32..]
            .chunks_exact(4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect();
        Ok(())
    }

    fn keysym(&self, keycode: u8, state: u16) -> u32 {
        let per = self.keysyms_per.max(1);
        let Some(row) = (keycode.wrapping_sub(self.min_keycode) as usize)
            .checked_mul(per)
            .and_then(|o| self.keymap.get(o..o + per))
        else {
            return 0;
        };
        let group = ((state >> 13) & 3) as usize;
        let shift = usize::from(state & 1 != 0);
        let pick = |col: usize| row.get(col).copied().filter(|k| *k != 0);
        let base = group * 2;
        let ks = pick(base + shift)
            .or_else(|| pick(base))
            .or_else(|| pick(shift))
            .or_else(|| pick(0))
            .unwrap_or(0);
        // Caps Lock: harflar katta bo'ladi.
        if state & 2 != 0 && shift == 0 {
            if let Some(c) = keysym_char(ks) {
                let up: Vec<char> = c.to_uppercase().collect();
                if up.len() == 1 && up[0] != c {
                    return char_keysym(up[0]);
                }
            }
        }
        ks
    }
}

pub(crate) fn char_keysym(c: char) -> u32 {
    let u = c as u32;
    if (0x20..0x7f).contains(&u) || (0xa0..0x100).contains(&u) {
        u
    } else {
        0x0100_0000 + u
    }
}

/// Kirill keysym'lari (0x6a1..0x6ff) → Unicode.
const CYRILLIC: [(u32, char); 30] = [
    (0x6a3, 'ё'),
    (0x6b3, 'Ё'),
    (0x6ae, 'ў'),
    (0x6be, 'Ў'),
    (0x6a6, 'і'),
    (0x6b6, 'І'),
    (0x6a4, 'є'),
    (0x6b4, 'Є'),
    (0x6a7, 'ї'),
    (0x6b7, 'Ї'),
    (0x6ad, 'ґ'),
    (0x6bd, 'Ґ'),
    (0x6a8, 'ј'),
    (0x6b8, 'Ј'),
    (0x6a9, 'љ'),
    (0x6b9, 'Љ'),
    (0x6aa, 'њ'),
    (0x6ba, 'Њ'),
    (0x6ab, 'ћ'),
    (0x6bb, 'Ћ'),
    (0x6ac, 'ќ'),
    (0x6bc, 'Ќ'),
    (0x6af, 'џ'),
    (0x6bf, 'Џ'),
    (0x6a2, 'ѓ'),
    (0x6b2, 'Ѓ'),
    (0x6a5, 'ѕ'),
    (0x6b5, 'Ѕ'),
    (0x6a1, 'ђ'),
    (0x6b1, 'Ђ'),
];
const KOI8: &str = "юабцдефгхийклмнопярстужвьызшэщчъ";

/// `RESOURCE_MANAGER` matnidan `Xft.dpi` qiymati.
pub fn parse_xft_dpi(text: &str) -> Option<f32> {
    text.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        (k.trim() == "Xft.dpi")
            .then(|| v.trim().parse::<f32>().ok())
            .flatten()
            .filter(|d| (48.0..=480.0).contains(d))
    })
}

/// Keysym → kiritiladigan belgi (bo'lsa).
pub fn keysym_char(ks: u32) -> Option<char> {
    match ks {
        0x20..=0x7e | 0xa0..=0xff => char::from_u32(ks),
        // Raqamli klaviatura (NumLock yoqilgan).
        0xffb0..=0xffb9 => char::from_digit(ks - 0xffb0, 10),
        0xffaa..=0xffaf => Some(b"*+,-./"[(ks - 0xffaa) as usize] as char),
        0xffbd => Some('='),
        0x6c0..=0x6df => KOI8.chars().nth((ks - 0x6c0) as usize),
        0x6e0..=0x6ff => KOI8
            .chars()
            .nth((ks - 0x6e0) as usize)
            .and_then(|c| c.to_uppercase().next()),
        0x6a1..=0x6bf => CYRILLIC.iter().find(|(k, _)| *k == ks).map(|(_, c)| *c),
        0x0100_0000.. => char::from_u32(ks - 0x0100_0000),
        _ => None,
    }
}

/// O'lik tugmalar (dead keys): keysym → (alohida yozilgandagi belgi, juftlar jadvali).
/// Jadval: "asos natija asos natija ...".
const DEAD: &[(u32, char, &str)] = &[
    (0xfe50, '`', "aàeèiìoòuùAÀEÈIÌOÒUÙnǹNǸ"),
    (
        0xfe51,
        '´',
        "aáeéiíoóuúyýAÁEÉIÍOÓUÚYÝcćCĆnńNŃsśSŚzźZŹgǵGǴlĺLĹrŕRŔ",
    ),
    (0xfe52, '^', "aâeêiîoôuûAÂEÊIÎOÔUÛcĉCĈgĝGĜsŝSŜ"),
    (0xfe53, '~', "aãoõnñAÃOÕNÑiĩIĨuũUŨ"),
    (0xfe54, '¯', "aāeēiīoōuūAĀEĒIĪOŌUŪ"),
    (0xfe55, '˘', "aăgğoŏuŭAĂGĞOŎUŬ"),
    (0xfe57, '¨', "aäeëiïoöuüyÿAÄEËIÏOÖUÜ"),
    (0xfe58, '°', "aåuůAÅUŮ"),
    (0xfe5a, 'ˇ', "cčsšzžrřnňeěCČSŠZŽRŘNŇEĚ"),
    (0xfe5b, '¸', "cçsşCÇSŞ"),
];

/// O'lik tugma keysym'i bo'lsa, `true`.
pub fn is_dead(ks: u32) -> bool {
    DEAD.iter().any(|(k, ..)| *k == ks)
}

/// O'lik tugma + keyingi belgi → yozilajak matn. Bo'sh joy yoki o'sha tugmaning
/// o'zi — urg'u belgisining o'zi; jadvalda yo'q juft — urg'u va belgi alohida.
pub fn compose(dead: u32, next: Option<char>) -> String {
    let Some((_, accent, pairs)) = DEAD.iter().find(|(k, ..)| *k == dead) else {
        return next.map(String::from).unwrap_or_default();
    };
    let Some(c) = next else {
        return accent.to_string();
    };
    if c == ' ' {
        return accent.to_string();
    }
    let chars: Vec<char> = pairs.chars().collect();
    chars
        .chunks(2)
        .find(|p| p[0] == c)
        .map_or_else(|| format!("{accent}{c}"), |p| p[1].to_string())
}

/// Keysym → brauzerdagi `KeyboardEvent.key` nomi.
pub fn key_name(ks: u32) -> Option<&'static str> {
    Some(match ks {
        0xff0d | 0xff8d => "Enter",
        0xff1b => "Escape",
        0xff08 => "Backspace",
        0xff09 | 0xfe20 => "Tab",
        0xffff | 0xff9f => "Delete",
        0xff63 | 0xff9e => "Insert",
        0xff95 => "Home",
        0xff96 => "ArrowLeft",
        0xff97 => "ArrowUp",
        0xff98 => "ArrowRight",
        0xff99 => "ArrowDown",
        0xff9a => "PageUp",
        0xff9b => "PageDown",
        0xff9c => "End",
        0xffbe..=0xffc9 => [
            "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
        ][(ks - 0xffbe) as usize],
        0xff51 => "ArrowLeft",
        0xff52 => "ArrowUp",
        0xff53 => "ArrowRight",
        0xff54 => "ArrowDown",
        0xff50 => "Home",
        0xff57 => "End",
        0xff55 => "PageUp",
        0xff56 => "PageDown",
        0x20 => " ",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keysyms_to_text() {
        assert_eq!(keysym_char(0x61), Some('a'));
        assert_eq!(keysym_char(0x6c1), Some('а'));
        assert_eq!(keysym_char(0x6f7), Some('В'));
        assert_eq!(keysym_char(0x6be), Some('Ў'));
        assert_eq!(keysym_char(0x0100_0493), Some('ғ'));
        assert_eq!(key_name(0xff0d), Some("Enter"));
        assert_eq!(keysym_char(0xffb7), Some('7'));
        assert_eq!(keysym_char(0xffad), Some('-'));
        assert_eq!(key_name(0xff96), Some("ArrowLeft"));
        assert_eq!(key_name(0xffc2), Some("F5"));
    }

    #[test]
    fn xft_dpi_from_resources() {
        assert_eq!(
            parse_xft_dpi("Xcursor.size:\t24\nXft.dpi:\t192\n"),
            Some(192.0)
        );
        assert_eq!(parse_xft_dpi("Xft.antialias: 1"), None);
        assert_eq!(parse_xft_dpi("Xft.dpi: 0"), None);
    }

    #[test]
    fn dead_keys_compose() {
        assert!(is_dead(0xfe51));
        assert_eq!(compose(0xfe51, Some('e')), "é");
        assert_eq!(compose(0xfe57, Some('O')), "Ö");
        assert_eq!(compose(0xfe55, Some('g')), "ğ");
        assert_eq!(compose(0xfe52, Some(' ')), "^");
        assert_eq!(compose(0xfe51, Some('x')), "´x");
        assert_eq!(compose(0xfe5a, None), "ˇ");
    }
}
