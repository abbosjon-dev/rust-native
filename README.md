# rust-native — bitta Rust kodi, 6 ta platforma

**Vazifa** — Rust va [Dioxus](https://dioxuslabs.com) asosidagi namunaviy ilova.
Bitta kod bazasidan quyidagilar uchun yig'iladi:

| Platforma | Buyruq | Natija |
|---|---|---|
| 🌐 Web | `dx serve --platform web` | WASM, brauzerda |
| 🪟 Windows | `dx bundle --platform desktop` | `.exe` / `.msi` |
| 🍎 macOS | `dx bundle --platform desktop` | `.app` / `.dmg` |
| 🐧 Linux | `dx bundle --platform desktop` | `.deb` / AppImage |
| 🤖 Android | `dx serve --platform android` | `.apk` |
| 📱 iOS | `dx serve --platform ios` | `.app` (simulator / qurilma) |

| Web | Mobil (390px) | Linux desktop |
|---|---|---|
| ![web](docs/web.png) | ![mobil](docs/mobile.png) | ![linux](docs/linux.png) |

## Arxitektura

```
crates/
├── core/        # vazifa-core — sof biznes mantiq (UI yo'q, I/O yo'q, 100% test)
└── app/         # vazifa — Dioxus UI + platformaga xos saqlash
    ├── src/main.rs         # kirish nuqtasi, App komponenti
    ├── src/components/     # UI komponentlari
    ├── src/storage.rs      # Web: localStorage · Desktop/Mobil: JSON fayl
    └── assets/main.css     # yorug'/qorong'i mavzu, mobil safe-area
```

**Asosiy qoida:** barcha mantiq `core` ichida yoziladi. U hech narsaga bog'liq emas,
shuning uchun har bir platformada bir xil ishlaydi va `cargo test` bilan tekshiriladi.
`app` faqat ko'rsatadi va foydalanuvchi harakatlarini `core`ga uzatadi.

## O'rnatish

```bash
# 1. Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# 2. Dioxus CLI
cargo install dioxus-cli --version "^0.7" --locked
# (tezroq: cargo binstall dioxus-cli)
```

Platformaga qarab qo'shimcha:

- **Web:** `rustup target add wasm32-unknown-unknown`
- **Linux:** `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev`
- **Windows:** WebView2 (Windows 10/11 da allaqachon bor)
- **macOS / iOS:** Xcode + `rustup target add aarch64-apple-ios aarch64-apple-ios-sim`
- **Android:** Android Studio (SDK + NDK), `ANDROID_HOME` va `ANDROID_NDK_HOME`
  o'zgaruvchilari, hamda `rustup target add aarch64-linux-android x86_64-linux-android`

## Ishga tushirish

`dx` buyruqlari `crates/app` papkasidan ishga tushiriladi:

```bash
cd crates/app
dx serve --platform desktop   # joriy OS uchun (hot-reload bilan)
dx serve --platform web       # http://localhost:8080
dx serve --platform android   # emulator yoki ulangan telefon
dx serve --platform ios       # iOS simulator (faqat macOS da)
```

Release yig'ish (natija `target/dx/vazifa/release/...` ichida):

```bash
dx bundle --platform web --release
dx bundle --platform desktop --release
dx bundle --platform android --release
dx bundle --platform ios --release
```

## Test va sifat

```bash
cargo test --workspace
cargo clippy -p vazifa --features desktop -- -D warnings
cargo fmt --all
```

GitHub Actions (`.github/workflows/ci.yml`) har push'da: fmt, clippy, testlar,
WASM tekshiruvi, Windows/macOS/Linux release build va Android/iOS kompilyatsiyasi.

## Nega Dioxus?

| | Dioxus | Tauri | Slint | egui |
|---|---|---|---|---|
| Hammasi Rust'da (UI ham) | ✅ | ❌ (UI JS/HTML) | ✅ (`.slint` DSL) | ✅ |
| Web + Desktop + Android + iOS | ✅ | ✅ | ✅ | ⚠️ mobil zaif |
| Hot-reload | ✅ | ✅ | ✅ | ❌ |
| React'ga o'xshash, o'rganish oson | ✅ | — | — | — |

Desktop/mobilda Dioxus tizimning webview'idan foydalanadi (ilova hajmi kichik,
Electron'dagidek brauzer qo'shib yuborilmaydi). Agar webview'siz, to'liq GPU
rendering kerak bo'lsa — `dioxus/native` (Blitz) yoki Slint'ga o'tish mumkin;
`core` crate o'zgarmaydi.
