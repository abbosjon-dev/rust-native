# rust-native — Nur UI

**Nur** — Rust'da 0 dan yozilgan o'zimizning UI tizimimiz. Tashqi kutubxona yo'q:
`crates/nur/Cargo.toml` dagi `[dependencies]` bo'limi bo'sh. Reaktivlik, ko'rinish
qurish, komponentlar, mavzu va platforma qatlami — hammasi shu repoda.

Rust kodi mashina kodiga kompilyatsiya qilinadi. Hozir birinchi platforma — **Web**
(WebAssembly). Arxitektura boshqa OS'lar uchun ham tayyorlangan (pastda).

| Web (yorug') | Web (qorong'i) | Telefon |
|---|---|---|
| ![web](docs/web-light.png) | ![qorong'i](docs/web-dark.png) | ![mobil](docs/mobile-dark.png) |

## Tez boshlash

```bash
rustup target add wasm32-unknown-unknown
cargo xtask serve          # build + http://127.0.0.1:8080
cargo test --workspace     # barcha testlar (brauzer kerak emas)
```

`cargo xtask build` — `dist/vazifa/` ga tayyor sayt (`index.html`, `nur.js`, `app.wasm`)
chiqaradi. Uni istalgan statik hostingga yuklash mumkin. `wasm-opt` o'rnatilgan bo'lsa,
fayl avtomatik qo'shimcha siqiladi.

## Yozish uslubi — Flutter kabi, widgetlar bilan

```rust
use nur::prelude::*;

fn app() -> impl Widget {
    let count = signal(0);

    Scaffold::new()
        .app_bar(AppBar::new().title(Text::new("Hisoblagich")))
        .body(Center::new(
            Column::new().spacing(16).cross_axis(CrossAxisAlignment::Center).children((
                Text::new(move || format!("Hisob: {}", count.get())).headline(),
                Row::new().spacing(8).children((
                    OutlinedButton::new("−1").on_pressed(move || count.update(|n| *n -= 1)),
                    FilledButton::new("+1")
                        .icon(Icons::ADD)
                        .on_pressed(move || count.update(|n| *n += 1)),
                )),
                Show::when(move || count.get() > 10, || Chip::new("Katta son!").primary()),
            )),
        ))
}

nur::start!(app);
```

O'z widgetingiz — `StatelessWidget`:

```rust
struct Greeting { name: String }

impl StatelessWidget for Greeting {
    fn build(self) -> impl Widget {
        Card::new().child(
            ListTile::new()
                .leading(Icon::new(Icons::STAR).color(Color::PRIMARY))
                .title(Text::new(format!("Salom, {}!", self.name)))
                .subtitle(Text::new("Nur widgetlari bilan yozildi")),
        )
    }
}
```

Qoidalar:

- **Hammasi widget.** `Text`, `Row`, `Card`, o'zingizning `struct`ingiz — barchasi
  `Widget`. Bolalar `.child(w)` yoki tuple bilan beriladi: `.children((a, b, c))`.
- **Statik yoki reaktiv.** `Text::new("matn")` bir marta yoziladi,
  `Text::new(move || ...)` esa reaktiv bo'ladi va faqat o'sha joy yangilanadi.
  Virtual DOM yo'q.
- **`Signal` — `Copy`.** Holat bemalol `move` bilan uzatiladi. Holat to'plamini
  `#[derive(Clone, Copy)] struct Store { ... }` qilib, widgetlarga berish qulay.
- **Flutter'dagi kabi API.** `EdgeInsets::symmetric(16, 24)`, `MainAxisAlignment::SpaceBetween`,
  `on_pressed`, `on_changed`, ishlovchisiz tugma avtomatik o'chirilgan holatda.
- **Kontekst.** `provide_context(x)` / `use_context::<T>()`. Masalan, `Messenger::of()`
  istalgan joydan `SnackBar` ko'rsatadi.
- **Xotira avtomatik tozalanadi.** Ekrandan olingan widget o'zining signallari,
  effektlari, ishlovchilari, taymerlari va DOM tugunlari bilan birga yo'q qilinadi.

### Widgetlar

| Guruh | Widgetlar |
|---|---|
| Joylashuv | `Column`, `Row`, `Wrap`, `Center`, `Padding`, `SizedBox`, `Expanded`, `Spacer`, `ConstrainedBox`, `Container` |
| Matn va belgi | `Text` (`display`/`headline`/`title`/`label`/`caption`), `Icon`, `Icons::*` (o'zimiz chizgan SVG) |
| Tugmalar | `FilledButton`, `TonalButton`, `OutlinedButton`, `TextButton`, `IconButton`, `FloatingActionButton` |
| Kiritish | `TextField` (label, hint, xato, belgi), `Checkbox`, `Switch`, `SegmentedButton<T>` |
| Material | `Scaffold`, `AppBar`, `Card`, `ListTile`, `Divider`, `Chip`, `LinearProgress` |
| Xabarlar | `Messenger::of().show(SnackBar::new(..).action("Qaytarish", ..))` |
| Dinamik | `Show::when(..).otherwise(..)`, `ListView::builder(ro'yxat, kalit, quruvchi)` |
| Uslub | `Color::PRIMARY`/`hex`/`rgb`, `EdgeInsets`, `TextAlign`, `FontWeight`, `ThemeMode` |

| Snackbar + "Qaytarish" |
|---|
| ![snackbar](docs/snackbar.png) |

## Arxitektura

```
crates/nur/                 ← UI tizimi (framework)
├── src/reactive.rs         signal, effect, memo, batch, kontekst, egalik daraxti
├── src/view.rs             Widget, StatelessWidget, El builder, statik/reaktiv xossalar
├── src/flow.rs             show / when / each (kalitli ro'yxat)
├── src/widgets/            Flutter uslubidagi widgetlar (layout, text, button, input,
│                           material, messenger, dynamic, icon, style)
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
                                         │  widgetlar (Flutter uslubi)
  Nur UI               widgets · theme · view · flow
                                         │
                               reactive (signal/effect)
                                         │  Backend trait
  platforma           web.rs (WASM)   mock.rs (test)   …kelajakda native
```

### Boshqa OS'larga yo'l

Nur hech qachon DOM'ni to'g'ridan-to'g'ri chaqirmaydi, faqat `Backend` trait orqali
ishlaydi (20 ta metod: element yaratish, xossa, voqea, taymer, ombor…). Yangi platforma
qo'shish uchun shu traitni amalga oshirish kifoya. Ilova kodi va UI tizimi o'zgarmaydi.

| Platforma | Holat | Reja |
|---|---|---|
| Web (WASM) | ✅ ishlaydi | — |
| Test / SSR | ✅ `mock` backend | — |
| Windows / macOS / Linux | ⏳ | o'z layout + GPU renderer (`wgpu`) yoki tizim webview'i |
| Android / iOS | ⏳ | xuddi shu renderer + platforma oynasi/kiritish |

## Sifat

- `cargo test --workspace`: reaktiv yadro, ko'rinish/ro'yxat algoritmlari, ilova
  mantig'i, har bir widget va to'liq UI stsenariylari (qo'shish, tahrirlash, o'chirish +
  qaytarish, filtr, mavzu, saqlash). Taymerlar mock'da soxta vaqt bilan sinaladi.
  Xotira oqishi ham tekshiriladi: 200+ amaldan keyin tugunlar, ishlovchilar va
  signallar soni boshlang'ich holatga qaytadi.
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- CI: `.github/workflows/ci.yml`.
