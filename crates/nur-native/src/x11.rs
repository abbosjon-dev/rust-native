//! # X11: Xlib'siz, to'g'ridan-to'g'ri protokol bilan oyna
//!
//! Faqat kerakli so'rovlar: ulanish (MIT-MAGIC-COOKIE bilan), `CreateWindow`,
//! oyna nomi, `WM_DELETE_WINDOW`, `CreateGC`, `PutImage` (rasmni bo'laklab),
//! `GetKeyboardMapping` va voqealarni o'qish. Hammasi `std::os::unix::net` ustida.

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
    keysyms_per: usize,
    keymap: Vec<u32>,
    pub window: u32,
    gc: u32,
    wm_protocols: u32,
    wm_delete: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum XEvent {
    Expose,
    Resize(u16, u16),
    Motion(i16, i16),
    Press(u8, i16, i16),
    Release(u8, i16, i16),
    Key { keysym: u32, state: u16 },
    Leave,
    Close,
}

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
    pub fn connect(title: &str, w: u16, h: u16) -> io::Result<Conn> {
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
            keysyms_per: 0,
            keymap: Vec::new(),
            window: 0,
            gc: 0,
            wm_protocols: 0,
            wm_delete: 0,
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

        c.gc = c.new_id();
        let mut r = vec![55, 0];
        r.extend_from_slice(&4u16.to_le_bytes());
        r.extend_from_slice(&c.gc.to_le_bytes());
        r.extend_from_slice(&c.window.to_le_bytes());
        r.extend_from_slice(&0u32.to_le_bytes());
        c.sock.write_all(&r)?;

        // Klaviatura xaritasi: keycode → keysym'lar.
        let count = max_keycode - min_keycode + 1;
        let mut r = vec![101, 0];
        r.extend_from_slice(&2u16.to_le_bytes());
        r.extend_from_slice(&[min_keycode, count, 0, 0]);
        c.sock.write_all(&r)?;
        let reply = c.reply()?;
        c.keysyms_per = reply[1] as usize;
        c.keymap = reply[32..]
            .chunks_exact(4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect();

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
        let mut r = vec![18, 0];
        let len = 6 + (data.len() + pad4(data.len())) / 4;
        r.extend_from_slice(&(len as u16).to_le_bytes());
        r.extend_from_slice(&self.window.to_le_bytes());
        r.extend_from_slice(&prop.to_le_bytes());
        r.extend_from_slice(&ty.to_le_bytes());
        r.extend_from_slice(&[format, 0, 0, 0]);
        r.extend_from_slice(&((data.len() / (format as usize / 8)) as u32).to_le_bytes());
        r.extend_from_slice(data);
        r.extend(std::iter::repeat_n(0, pad4(data.len())));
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
                    // Voqea: keyinroq o'qish uchun buferda qoldiramiz — oddiylik uchun
                    // ulanish paytida kelgan voqealar e'tiborsiz (Expose keyin yana keladi).
                    self.buf.drain(..32);
                }
            }
        }
    }

    fn fill(&mut self) -> io::Result<usize> {
        let mut tmp = [0u8; 4096];
        let n = self.sock.read(&mut tmp)?;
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
        while self.buf.len() >= 32 {
            let e: Vec<u8> = self.buf.drain(..32).collect();
            let i16_at = |o: usize| i16::from_le_bytes([e[o], e[o + 1]]);
            let u16_at = |o: usize| u16::from_le_bytes([e[o], e[o + 1]]);
            match e[0] & 0x7f {
                0 => eprintln!("nur-native: X11 xatosi {} (so'rov {})", e[1], e[10]),
                1 => {
                    let extra = u32::from_le_bytes([e[4], e[5], e[6], e[7]]) as usize * 4;
                    let skip = extra.min(self.buf.len());
                    self.buf.drain(..skip);
                }
                2 => {
                    let state = u16_at(28);
                    events.push(XEvent::Key {
                        keysym: self.keysym(e[1], state),
                        state,
                    });
                }
                4 => events.push(XEvent::Press(e[1], i16_at(24), i16_at(26))),
                5 => events.push(XEvent::Release(e[1], i16_at(24), i16_at(26))),
                6 => events.push(XEvent::Motion(i16_at(24), i16_at(26))),
                8 => events.push(XEvent::Leave),
                12 => events.push(XEvent::Expose),
                22 => events.push(XEvent::Resize(u16_at(20), u16_at(22))),
                33 => {
                    let atom = u32::from_le_bytes([e[12], e[13], e[14], e[15]]);
                    if atom == self.wm_delete {
                        events.push(XEvent::Close);
                    }
                }
                _ => {}
            }
        }
        Ok(events)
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

fn char_keysym(c: char) -> u32 {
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

/// Keysym → kiritiladigan belgi (bo'lsa).
pub fn keysym_char(ks: u32) -> Option<char> {
    match ks {
        0x20..=0x7e | 0xa0..=0xff => char::from_u32(ks),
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

/// Keysym → brauzerdagi `KeyboardEvent.key` nomi.
pub fn key_name(ks: u32) -> Option<&'static str> {
    Some(match ks {
        0xff0d | 0xff8d => "Enter",
        0xff1b => "Escape",
        0xff08 => "Backspace",
        0xff09 | 0xfe20 => "Tab",
        0xffff => "Delete",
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
    }
}
