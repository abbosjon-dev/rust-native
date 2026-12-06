# rust-native — Nur UI

**Nur** — Rust'da 0 dan yozilgan o'zimizning UI tizimimiz. Tashqi kutubxona yo'q:
`crates/nur/Cargo.toml` dagi `[dependencies]` bo'limi bo'sh. Reaktivlik, ko'rinish
qurish, komponentlar, mavzu va platforma qatlami — hammasi shu repoda.

Rust kodi mashina kodiga kompilyatsiya qilinadi. Hozir birinchi platforma — **Web**
(WebAssembly). Arxitektura boshqa OS'lar uchun ham tayyorlangan (pastda).

| Web (yorug') | Telefon (qorong'i) |
|---|---|
| ![web](docs/web-light.png) | ![mobil](docs/mobile-dark.png) |

## Tez boshlash

```bash
rustup target add wasm32-unknown-unknown
cargo xtask serve          # build + http://127.0.0.1:8080
cargo test --workspace     # barcha testlar (brauzer kerak emas)
```

`cargo xtask build` — `dist/vazifa/` ga tayyor sayt (`index.html`, `nur.js`, `app.wasm`)
chiqaradi. Uni istalgan statik hostingga yuklash mumkin. `wasm-opt` o'rnatilgan bo'lsa,
fayl avtomatik qo'shimcha siqiladi.

## Yozish uslubi

```rust
use nur::prelude::*;

fn app() -> El {
    let count = signal(0);

    col().gap(12).pad(24)
        .child(h1(move || format!("Hisob: {}", count.get())))
        .child(
            row().gap(8)
                .child(button("−1").on_click(move || count.update(|n| *n -= 1)))
                .child(button("+1").primary().on_click(move || count.update(|n| *n += 1))),
        )
        .child(when(move || count.get() > 10, || badge("Katta son!")))
}

nur::start!(app);
```

Qoidalar:

- **Zanjirli builder.** Har bir metod elementni qaytaradi: `col().gap(12).child(...)`.
- **Statik yoki reaktiv.** `"matn"` bir marta yoziladi. `move || ...` reaktiv bo'ladi
  va faqat o'sha joy yangilanadi. Virtual DOM yo'q, butun sahifa qayta chizilmaydi.
- **`Signal` — `Copy`.** Closure'larga `move` bilan bemalol uzatiladi.
- **Boshqaruv oqimi:** `show(shart, ha, yo'q)`, `when(shart, ha)`,
  `each(ro'yxat, kalit, chizish)`.
- **Xotira avtomatik tozalanadi.** Ekrandan olingan qism o'zining signallari,
  effektlari, voqea ishlovchilari va DOM tugunlari bilan birga yo'q qilinadi.

## Arxitektura

```
crates/nur/                 ← UI tizimi (framework)
├── src/reactive.rs         signal, effect, memo, batch, egalik daraxti
├── src/view.rs             El builder, text, IntoView, statik/reaktiv xossalar
├── src/flow.rs             show / when / each (kalitli ro'yxat)
├── src/ui.rs               komponentlar: button, text_input, checkbox, card, segmented…
├── src/theme.rs            ranglar → CSS o'zgaruvchilari, yorug'/qorong'i rejim
├── src/backend.rs          Backend trait — platforma abstraksiyasi
├── src/web.rs              brauzer backendi (FFI, wasm-bindgen'siz)
├── src/mock.rs             xotiradagi DOM: testlar va SSR
└── js/nur.js               ~100 qatorli JS ko'prik (DOM amallari)

apps/vazifa/                ← namunaviy ilova
├── src/model.rs            sof mantiq (UI'siz)
├── src/app.rs              ko'rinish
└── tests/ui.rs             UI testlari (mock DOM'da)

xtask/                      ← build va lokal server (faqat std)
```

Qatlamlar qat'iy ajratilgan:

```
  ilova (apps/*)        model.rs  ──  app.rs
                                         │  builder uslubi
  Nur UI                  ui · theme · view · flow
                                         │
                               reactive (signal/effect)
                                         │  Backend trait
  platforma           web.rs (WASM)   mock.rs (test)   …kelajakda native
```

### Boshqa OS'larga yo'l

Nur hech qachon DOM'ni to'g'ridan-to'g'ri chaqirmaydi, faqat `Backend` trait orqali
ishlaydi (19 ta metod: element yaratish, xossa, voqea, ombor…). Yangi platforma
qo'shish uchun shu traitni amalga oshirish kifoya. Ilova kodi va UI tizimi o'zgarmaydi.

| Platforma | Holat | Reja |
|---|---|---|
| Web (WASM) | ✅ ishlaydi | — |
| Test / SSR | ✅ `mock` backend | — |
| Windows / macOS / Linux | ⏳ | o'z layout + GPU renderer (`wgpu`) yoki tizim webview'i |
| Android / iOS | ⏳ | xuddi shu renderer + platforma oynasi/kiritish |

## Sifat

- `cargo test --workspace`: reaktiv yadro, ko'rinish/ro'yxat algoritmlari, ilova
  mantig'i va to'liq UI stsenariylari (qo'shish, tahrirlash, filtr, saqlash).
  Xotira oqishi ham tekshiriladi: 250 ta amaldan keyin tugunlar, ishlovchilar va
  signallar soni boshlang'ich holatga qaytadi.
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- CI: `.github/workflows/ci.yml`.
