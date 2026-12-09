# rust-native — Nur UI

**Nur** — Rust'da 0 dan yozilgan o'zimizning UI tizimimiz. Tashqi kutubxona yo'q:
`crates/nur/Cargo.toml` dagi `[dependencies]` bo'limi bo'sh. Reaktivlik, ko'rinish
qurish, komponentlar, mavzu va platforma qatlami — hammasi shu repoda.

Rust kodi mashina kodiga kompilyatsiya qilinadi. Platformalar: **Web** (WebAssembly) va
**native Linux oynasi** (prototip, brauzersiz — o'z CSS, layout, shrift va rasterizatori
bilan, pastda). Ilova kodi ikkalasida ham bir xil.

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
| Kiritish | `TextField` (label, hint, xato, belgi, `.clearable()`, `.lines(n)` — ko'p qatorli; `TextField::date`, `TextField::search`), `Checkbox`, `Switch`, `SegmentedButton<T>`, `DropdownButton<T>`, `Slider` |
| Material | `Scaffold`, `AppBar`, `Card`, `ListTile`, `Divider`, `Chip`, `LinearProgress` |
| Xabarlar | `Messenger::of().show(SnackBar::new(..).action("Qaytarish", ..))` |
| Dialoglar | `show_dialog(\|dialog\| AlertDialog::new()..)`, `Dialog`, `show_bottom_sheet`, `BottomSheet` |
| Navigatsiya | `App`, `Navigator` (`push`, `push_named`, `pop`, `pop_to_root`), `BackButton`, `Drawer` |
| Yorliqlar | `TabBar<T>` (`.tab(..)`, `.badge(..)`), `Tabs` (yorliq + tarkib) |
| Dinamik | `Show::when(..).otherwise(..)`, `ListView::builder(ro'yxat, kalit, quruvchi)`, `ReorderableListView` |
| Grafik | `BarChart::new(\|\| Vec<Bar>)` — ustunli grafik, tooltip va jadval ko'rinishi bilan |
| Uslub | `Color::PRIMARY`/`hex`/`rgb`, `EdgeInsets`, `TextAlign`, `FontWeight`, `ThemeMode` |

### Sahifalar: `App` va `Navigator`

```rust
fn app() -> impl Widget {
    App::new()
        .theme_mode(theme)
        .home(HomePage)
        .route("/mahsulot/:id", |args| ProductPage { id: args.parse("id").unwrap_or(0) })
}

impl StatelessWidget for HomePage {
    fn build(self) -> impl Widget {
        let nav = Navigator::of();
        Scaffold::new()
            .app_bar(AppBar::new().title(Text::new("Do'kon")))
            .body(FilledButton::new("7-mahsulot").on_pressed(move || {
                nav.push_named("/mahsulot/7");
            }))
    }
}
```

- `nav.push(|| Sahifa)` — nomsiz sahifa, `nav.push_named("/yo'l")` — nomli,
  `nav.pop()`, `nav.pop_to_root()`.
- Ichki sahifada `AppBar` o'zi "Orqaga" tugmasini qo'yadi (Flutter'dagidek).
- Pastdagi sahifalar o'chirilmaydi, yashiriladi. Qaytganda yozilgan matn ham joyida turadi.
- Web'da brauzer tarixi bilan ishlaydi: "Orqaga"/"Oldinga" tugmalari, manzil
  `#/mahsulot/7`, sahifani yangilash va to'g'ridan-to'g'ri havola.

### Dialoglar

```rust
FilledButton::new("O'chirish").on_pressed(move || {
    show_dialog(move |dialog| {
        AlertDialog::new()
            .icon(Icons::DELETE)
            .danger()
            .title("Vazifani o'chirasizmi?")
            .content("Bu amalni ortga qaytarib bo'lmaydi.")
            .actions((
                TextButton::new("Bekor qilish").on_pressed(move || dialog.close()),
                FilledButton::new("O'chirish").on_pressed(move || {
                    delete();
                    dialog.close();
                }),
            ))
    });
})
```

- `Escape` yoki fonni bosish dialogni yopadi. `.dismissible(false)` bilan buni o'chirish mumkin.
- Ochiq dialog paytida orqadagi sahifa `inert` bo'ladi. Fokus dialog ichida aylanadi.
- `Dialog::new().child(..)` — istalgan tarkibli dialog. Bir nechta dialog ustma-ust ochilishi mumkin.

### Menyu, pastki panel va yorliqlar

```rust
// Chap menyu: bosh sahifada AppBar o'zi "Menyu" tugmasini qo'yadi.
Scaffold::new()
    .app_bar(AppBar::new().title(Text::new("Vazifa")))
    .drawer(|| Drawer::new().children((
        ListTile::new().title(Text::new("Statistika")).on_tap(|| {
            Navigator::of().push_named("/statistika");
        }),
    )))

// Pastki panel.
show_bottom_sheet(|sheet| {
    ListTile::new().title(Text::new("Hammasini belgilash")).on_tap(move || sheet.close())
});

// Yorliqlar: qiymatli panel yoki tarkibli `Tabs`.
TabBar::new(filter).tab(Filter::All, "Hammasi").badge(move || count.get().to_string());
Tabs::new()
    .tab_icon(Icons::CHART, "Umumiy", Overview)
    .tab("Bajarilgan", DoneList)
```

- Yorliqlarni klaviaturada ham boshqarish mumkin: `←`/`→`, `Home`/`End`. Ekran
  o'quvchilar uchun `role="tablist"`/`"tab"` belgilangan.
- `Tabs` yashirilgan yorliqning holatini saqlaydi: yozilgan matn yo'qolmaydi.
- `Navigator::of()` dialog, menyu va pastki panel ichida ham ishlaydi.
- Sahifa o'tishlari yo'nalishni biladi: yangi sahifa o'ngdan, orqaga qaytilganda
  oldingisi chapdan kiradi. Tizimda "harakatni kamaytirish" yoqilgan bo'lsa,
  animatsiyalar o'chadi.

| Statistika (`Tabs`) | Menyu (`Drawer`) | Pastki panel |
|---|---|---|
| ![statistika](docs/stats.png) | ![menyu](docs/mobile-drawer.png) | ![panel](docs/mobile-sheet.png) |

### Tanlash: `DropdownButton`, `Slider`, sana

```rust
DropdownButton::new(priority)          // Signal<Priority>
    .label("Muhimlik")
    .items(Priority::OPTIONS)          // [(Priority::High, "Yuqori"), ...]
    .on_changed(move |p| save(p));

Slider::new(minutes)                   // Signal<i32>
    .range(5, 120)
    .step(5)
    .label("Davomiyligi")
    .value_text(|m| format!("{m} daqiqa"));

TextField::date(due).label("Muddat");  // Signal<String>: "2026-12-07" yoki ""
let bugun = nur::today();              // foydalanuvchining mahalliy sanasi
```

- Uchalasi ham platformaning o'z elementiga quriladi (`<select>`, `<input type=range>`,
  `<input type=date>`). Telefonda tizimning ro'yxati va sana g'ildiragi ochiladi,
  klaviatura va ekran o'quvchilar alohida kodsiz ishlaydi.
- `Slider` butun son bilan ishlaydi. `f32`ni matnga aylantirish wasm'ga ~17 KB
  qo'shardi, interfeysda esa deyarli har doim butun qadam kerak.
- Vazifa ilovasida har bir vazifaga muhimlik va muddat berish mumkin. Ro'yxatda
  "Muhim", "Bugun", "Ertaga", "2 kun kechikdi" kabi belgilar chiqadi, statistikada
  muddati o'tganlar soni ko'rsatiladi. Eski saqlangan ma'lumot (`vazifa/1`) ham o'qiladi.

- Ro'yxatni "Boshqa amallar" panelidan saralash mumkin: qo'shilgan tartibda, muddat
  yoki muhimlik bo'yicha. Tanlov saqlanadi va sarlavhada belgi bilan ko'rinadi.

| Ro'yxat: muhimlik va muddat | Tahrirlash (telefon) | Saralash | Muddat bo'yicha |
|---|---|---|---|
| ![ro'yxat](docs/web-light.png) | ![tahrirlash](docs/mobile-task.png) | ![saralash](docs/mobile-sort.png) | ![saralangan](docs/mobile-sorted.png) |

### Qidiruv va fayllar

```rust
TextField::search(query).hint("Qidirish");   // lupa + "Tozalash" (×) tugmasi

nur::save_file("vazifalar.txt", "text/plain", &data);   // web'da — yuklab olish

FilePicker::new(TonalButton::new("Fayldan yuklash"))  // istalgan widgetni o'raydi
    .accept(".txt,text/plain")
    .on_picked(|file| import(&file.name, &file.text));
```

- `FilePicker` ichida ko'rinmas `<input type=file>` bor. Klaviaturada Tab bilan unga
  kelish va Enter bilan ochish mumkin, fokus halqasi tashqi widgetda ko'rinadi.
- Vazifa ilovasida ro'yxat ustida qidiruv maydoni bor: yorliqlardagi sonlar ham
  qidiruvga moslashadi, Escape qidiruvni tozalaydi.
- "Boshqa amallar" panelidan barcha vazifalarni `.txt` faylga saqlash va fayldan
  qo'shish mumkin. Takroriy vazifalar o'tkazib yuboriladi, import'ni "Qaytarish"
  bilan bekor qilish mumkin.
- Katta-kichik harf farqsiz qidiruv lotin va kirill (o'zbekcha Ў Қ Ғ Ҳ bilan)
  harflari uchun o'zimiz yozgan kichik funksiya bilan ishlaydi: standart
  `to_lowercase` wasm'ga ~18 KB qo'shardi.

### Sarlavha

```rust
nur::document_title(move || format!("{} — Vazifa", title.get()));
```

Signal o'zgarsa sarlavha yangilanadi; sahifa yopilganda oldingisi qaytadi. Web'da
`document.title`, native'da oyna nomi (X11 `_NET_WM_NAME`, Wayland `xdg_toplevel.set_title`
va o'zimiz chizadigan sarlavha paneli). Vazifa sahifasida — vazifa nomi.

### Ko'p qatorli matn

```rust
TextField::new(notes).label("Izoh").lines(4).on_blur(save);   // <textarea rows=4>
```

Enter yangi qator boshlaydi (`on_submitted` chaqirilmaydi). Vazifa sahifasida "Izoh"
maydoni bor: fokus ketganda saqlanadi, faylga `#<TAB>matn` qatori bo'lib yoziladi
(eski fayllar o'zgarishsiz o'qiladi). Native backendda matn so'z chegaralarida
qatorlarga o'raladi; ↑/↓ qatorlar orasida, Home/End qator chetiga o'tadi, sichqoncha
bosilgan qatorga kursor qo'yadi. Sig'maydigan matn maydon ichida aylanadi: g'ildirak
va o'z aylantirish chizig'i bilan (sahifa joyida qoladi); kursor siljiganda (yozish,
strelkalar) maydon uni ko'rinishga olib keladi, faqat g'ildirak bilan aylantirilganda esa
joyida turadi.

### Vazifa ichidagi qadamlar

Har bir vazifa sahifasida "Qadamlar" kartasi bor: qadam qo'shish (Enter), belgilash
va o'chirish. Ro'yxatda vazifa ostida `2/4` kabi belgi chiqadi, hammasi bajarilsa
yashil bo'ladi. Qadamlarni sudrab tartiblash mumkin (pastda).

| Qidiruv | Amallar paneli | Qadamlar |
|---|---|---|
| ![qidiruv](docs/mobile-search.png) | ![amallar](docs/mobile-sheet.png) | ![qadamlar](docs/mobile-steps.png) |

### Sudrab tartiblash: `ReorderableListView`

```rust
ReorderableListView::builder(
    move || steps.get(),
    |step: &Step| step.id,            // barqaror u64 kalit
    |step| StepTile { step },
)
.enabled(move || sort.get() == Sort::Added)   // reaktiv: o'chiq paytda dastaklar yo'q
.on_reorder(move |from, to| steps.update(|s| {
    let item = s.remove(from);
    s.insert(to, item);
}));
```

- Sichqoncha va barmoq: qator chetidagi dastakni (⋮⋮) bosib sudrash. Qatorlar
  ko'rsatkich ortidan darhol joy almashadi. Ro'yxat kalitli bo'lgani uchun tugunlar
  qayta qurilmaydi, faqat ko'chiriladi: checkbox holati va fokus saqlanadi.
- Klaviatura: dastakda `↑`/`↓` bitta qatorga, `Home`/`End` boshiga/oxiriga ko'chiradi.
- Ro'yxat holati ilovada qoladi, widget faqat `on_reorder(from, to)` ni chaqiradi.
- Brauzerda pointer voqealari ishlatiladi (`setPointerCapture`, `elementFromPoint`).
  Rust tomoniga faqat "ko'rsatkich qaysi qator ustida" degan kalit keladi.
  Koordinata va o'lchamlar kerak emas, shuning uchun mock backend'da ham
  `dom.drag(dastak, "1", &["3", "4"])` bilan to'liq sinaladi.

### Boshqariladigan `Checkbox` va `Switch`

Flutter'dagidek, ko'rinish doim berilgan qiymatni aks ettiradi. Foydalanuvchi bosganda
brauzer belgini o'zi almashtiradi. Agar ilova qiymatni o'zgartirmasa, belgi darhol
qaytariladi. Masalan, takrorlanadigan vazifa bajarilganda u "bajarilmagan" holatda
qoladi, faqat muddati suriladi.

### Takrorlanadigan vazifalar

Vazifa sahifasida "Takrorlash" tanlovi bor: har kuni, har hafta yoki har oy.

- Bunday vazifa bajarilgan deb belgilanganda o'chib ketmaydi. Muddati keyingi sanaga
  o'tadi, qadamlari qayta ochiladi va "Bajarildi. Keyingi muddat: 14-dekabr" xabari
  "Qaytarish" tugmasi bilan chiqadi.
- Kechikkan vazifada o'tib ketgan sanalar sakrab o'tiladi.
- Oylik takrorlashda kun oy oxiriga qisiladi: 31-yanvardan keyin 28-fevral keladi.
- Bosh ro'yxatni ham sudrab tartiblash mumkin, lekin faqat "Qo'shilgan tartibda",
  "Hammasi" yorlig'i va bo'sh qidiruv bilan. Aks holda tartiblashning ma'nosi yo'q,
  dastaklar yashiriladi.

Saqlash formati `vazifa/5`. Eski `vazifa/1`–`vazifa/4` ham o'qiladi.

| Qadamlarni sudrash | Takrorlanadigan vazifa |
|---|---|
| ![sudrash](docs/reorder.png) | ![takrorlash](docs/recurring.png) |

### Grafik: `BarChart`

Statistika sahifasidagi "So'nggi 7 kun" kartasi har kuni nechta vazifa bajarilganini
ko'rsatadi:

```rust
BarChart::new(move || {
    week.get()
        .into_iter()
        .map(|(day, n)| {
            Bar::new(WEEKDAYS[weekday(&day)], n)
                .detail(format!("{}, {}", format_date(&day), day_name(&day)))
                .highlight(day == today)
        })
        .collect()
})
.semantic_label("So'nggi 7 kunda bajarilgan vazifalar")
.value_text(|n| format!("{n} ta"))
```

Grafik o'qilishi oson bo'lishi uchun quyidagi qoidalarga amal qiladi:

- Bitta rang ishlatiladi: mavzuning asosiy rangi. U yorug' va qorong'i fonda kontrast
  bo'yicha tekshirilgan.
- Ustunlar ingichka (≤ 24px), faqat yuqori uchi yumaloq. Bitta asos chizig'i bor,
  legend yo'q, chunki qator bitta.
- Raqam faqat bugungi va eng katta ustun ustida yoziladi. Qolganlari sichqoncha
  ustiga kelganda yoki Tab bilan fokusda tooltip'da chiqadi.
- Har bir ustun ekran o'quvchiga "8-dekabr, seshanba: 2 ta" deb o'qiladi.
- "Jadval" tugmasi xuddi shu ma'lumotni jadval ko'rinishida ko'rsatadi.

Bajarilgan vazifalar kunlar bo'yicha saqlanadi, oxirgi 120 kun. Vazifa o'chirilsa
ham hisob qoladi. Belgi qaytarilsa yoki "Qaytarish" bosilsa, hisob kamayadi.

Grafik kalitli ro'yxat o'rniga yangi `dynamic(|| View)` primitividan foydalanadi. Bu
primitiv bog'liq signal o'zgarganda blokni butunlay qayta quradi. Bir necha ustun
uchun bu eng sodda yo'l va wasm'da ham eng arzoni: `each` + `show` bilan grafik
~6 KB qimmatroq chiqardi.

| Yorug' | Qorong'i |
|---|---|
| ![grafik](docs/chart.png) | ![grafik, qorong'i](docs/chart-dark.png) |

### Bosishlar qaysi elementga tegishli

`ListTile` kabi bosiladigan qator ichidagi tugma yoki checkbox bosilsa, qatorning
o'zi ishlamaydi, faqat o'sha element ishlaydi (Flutter'dagi gesture arena kabi).
Buning uchun alohida `stopPropagation` yozish shart emas.

| Vazifa sahifasi | Tasdiqlash dialogi | Telefon |
|---|---|---|
| ![sahifa](docs/task-page.png) | ![dialog](docs/dialog.png) | ![mobil](docs/mobile-dialog.png) |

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
│                           material, messenger, dialog, navigator, tabs, app, icon…)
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
  platforma           web.rs (WASM)   mock.rs (test)   nur-native (Wayland/X11)
```

### Boshqa OS'larga yo'l

Nur hech qachon DOM'ni to'g'ridan-to'g'ri chaqirmaydi, faqat `Backend` trait orqali
ishlaydi (24 ta metod: element yaratish, xossa, voqea, taymer, ombor, tarix…). Yangi platforma
qo'shish uchun shu traitni amalga oshirish kifoya. Ilova kodi va UI tizimi o'zgarmaydi.

| Platforma | Holat | Reja |
|---|---|---|
| Web (WASM) | ✅ ishlaydi | — |
| Test / SSR | ✅ `mock` backend | — |
| Linux (Wayland, X11) | 🧪 prototip — `nur-native` | GPU, inkremental chizish |
| Windows / macOS | ⏳ | `nur-native` renderer + Win32 / Cocoa oynasi |
| Android / iOS | ⏳ | xuddi shu renderer + platforma oynasi/kiritish |

## Native backend (`crates/nur-native`) — prototip

Brauzer ham, webview ham yo'q. Tashqi kutubxona ham yo'q (faqat `std`). Ilova
(`vazifa::app`) va butun Nur UI o'zgarmasdan, haqiqiy Linux oynasida ishlaydi:

```bash
cargo run -p vazifa-native --release              # Wayland yoki X11 oyna
cargo run -p vazifa-native --release -- --png a.png   # bitta kadrni PNG ga
```

| Yorug' | Qorong'i | Ochiladigan ro'yxat | Statistika | Dialog |
|---|---|---|---|---|
| ![](docs/native-light.png) | ![](docs/native-dark.png) | ![](docs/native-select.png) | ![](docs/native-stats.png) | ![](docs/native-dialog.png) |

Barcha rasmlar native rendererda chizilgan (`apps/vazifa-native/tests/native.rs`).

Nur `Backend` traitini amalga oshiradi va brauzerning kerakli qismini o'zi bajaradi:

```
crates/nur-native/src/
├── dom.rs      element daraxti (atribut, xossa, inline uslub, tinglovchilar)
├── css.rs      Nur mavzusining HAQIQIY CSS'ini o'qiydi: selektorlar, specificity,
│               !important, @media (qorong'i rejim, kenglik), psevdo-klasslar
├── style.rs    hisoblangan uslub: var(), calc/min/max/clamp, color-mix,
│               linear-gradient, box-shadow, SVG ikonkalar (data URL)
├── layout.rs   block, flex (grow/shrink/wrap/align/justify/auto margin), grid
│               (oddiy), absolute/fixed, matnni qatorlarga bo'lish, ellipsis
├── font.rs     TrueType o'quvchi (cmap 4/12, glyf, composite, .ttc), rangli emoji
│               (CBLC/CBDT), zaxira shriftlar, glif keshi
├── gsub.rs     OpenType GSUB (1/2/4/5/6/7-turlar): emoji ketma-ketliklarini birlashtirish
├── gpos.rs     OpenType GPOS: kerning (2-tur) va belgilarni ulash (4-tur)
├── img.rs      rasmlar: fayl va data: URL manbalari, base64, o'lcham keshi
├── jpeg.rs     JPEG o'quvchi: Huffman, progressive skanlar, IDCT, YCbCr → RGB
├── bidi.rs     o'ngdan chapga matn: Unicode bidi (W/N0/N/I qoidalari, L2), arab harf shakllari
├── anim.rs     @keyframes va transition: vaqt funksiyalari, oraliq qiymatlar
├── raster.rs   anti-aliasing'li rasterizator: path, egri chiziqlar, stroke,
│               yumaloq to'rtburchak, blur soyalar, gradient, kesish maskasi
├── svg.rs      SVG path (`d`) — ikonkalar uchun, yoylar bilan
├── render.rs   uslub → layout daraxti → chizish, z-index qatlamlari, hit-test
├── png.rs      PNG yozuvchi (deflate) va o'quvchi (inflate, Adam7, 16 bit) — skrinshot, emoji, rasmlar
├── window.rs   umumiy ish sikli: voqealar → backend → kadr → oyna
├── deco.rs     oyna sarlavhasi (kompozitor ramka chizmasa)
├── wayland.rs  Wayland protokoli (libwayland'siz): wl_shm, xdg-shell, XKB
│               klaviatura xaritasi, tugma takrori, wl_data_device bufer va PRIMARY
├── x11.rs      X11 protokoli to'g'ridan-to'g'ri socket orqali (libX11 siz)
└── lib.rs      NativeBackend: voqealar (bubbling, fokus, Tab, label, checkbox,
                dblclick, sudrash, g'ildirak), taymerlar, ombor, tarix; Headless
```

Sozlamalar (muhit o'zgaruvchilari): `NUR_SCALE=2` (HiDPI), `NUR_DARK=1`,
`NUR_FONT` / `NUR_FONT_BOLD` (shrift fayli), `NUR_FONT_FALLBACK` (zaxira shriftlar, `:` bilan), `NUR_UTC_OFFSET` (soat), `NUR_DUMP=1`
(layout daraxtini chiqarish), `NUR_DEBUG=1` (voqealar va kadr vaqti),
`NUR_BACKEND=wayland|x11` (oyna tizimini majburlash; standart: `WAYLAND_DISPLAY`
bo'lsa Wayland, bo'lmasa X11).

Wayland'da ham libc'dan faqat uchta funksiya olinadi (`sendmsg`/`recvmsg` — fayl
deskriptorlarini uzatish, `pipe2` — bufer). Kompozitor yuborgan XKB xaritasi o'zimiz
o'qiladi: guruhlar (masalan, lotin/kirill), Shift, CapsLock, Ctrl, AltGr, NumLock.
Ramkani kompozitor chizadi (`xdg-decoration`); u qo'llamasa (GNOME, weston) sarlavhani
o'zimiz chizamiz: nom, yig'ish/kattalashtirish/yopish tugmalari, sudrab surish, ikki
marta bosib kattalashtirish, chetlaridan o'lchamni o'zgartirish. Rangi ilovaning yuqori
chetidan olinadi (`NUR_CSD=1` — har doim o'zimiz chizamiz). HiDPI: masshtab
kompozitordan (`preferred_buffer_scale` yoki ekran `scale`) olinadi, oyna boshqa
ekranga o'tsa ham. Kasrli masshtab (1.25, 1.5 — `wp_fractional_scale_v1` va
`wp_viewporter` bilan: sway, KDE, GNOME) — bufer aynan kerakli o'lchamda chiziladi,
xiralashmaydi (`NUR_NO_FRACTIONAL=1` — o'chirish).
Ma'lumotlar `~/.local/share/nur/<ilova>/` da, yuklab olingan fayllar `~/Downloads` da.

`Headless` — oynasiz rejim: sinovlarda haqiqiy layout va chizish bilan bosish,
yozish va skrinshot (`NUR_SHOTS=papka cargo test -p vazifa-native`).

Rasmlar: `Image::new("rasm.png")` (web'da `<img>`) — fayl yo'li yoki `data:` URL.
PNG (8/16 bit, palitra, kulrang, shaffoflik, Adam7 interlace) va JPEG (baseline va
progressive, 4:2:0/4:2:2/4:4:4, kulrang, restart markerlari) o'zimizning
o'quvchilarimiz bilan ochiladi — natija libjpeg/Pillow bilan ±3 daraja ichida mos.
Tabiiy o'lcham va nisbat, `BoxFit` (`object-fit`: fill, contain, cover, none,
scale-down), `object-position` (kalit so'zlar, foiz, px), yumaloq burchaklar; kattalashtirish — bilinear, kichraytirish — o'rtacha.

![](docs/native-image.png)

Sichqoncha kursori CSS `cursor` dan: tugmalarda qo'l, matn maydonlarida I-kursor,
`grab`/`grabbing`, `not-allowed`, `*-resize`. X11'da — serverning `cursor` shrifti,
Wayland'da — kompozitor kursorlari (`wp_cursor_shape_v1`), u bo'lmasa o'zimiz chizgan
rasmlar; o'z sarlavhamiz chetlarida o'lcham o'zgartirish kursorlari.

`<select>` bosilganda o'zimiz chizgan ochiladigan ro'yxat chiqadi (sichqoncha, ↑/↓,
Enter, Escape; tashqarida bosish yopadi). Ochiq ro'yxatda harf bosilsa, shu harf
bilan boshlanadigan keyingi bandga o'tadi. `maxlength` native'da ham ishlaydi:
ortiqcha belgi yozilmaydi, qo'yilgan (paste) matn sig'ganicha qisqartiriladi.
`<input type=number>`: ↑/↓ `step` qadami bilan (`min`/`max` ichida, qadam to'riga
tushiriladi, Ctrl+Z qaytaradi), son bo'lmagan harflar yozilmaydi. Escape sahifadagi
matn belgilashni olib tashlaydi.

O'lik tugmalar (dead keys, masalan `us intl` tartibi): ´ + e → é, ¨ + O → Ö,
˘ + g → ğ; bo'sh joy yoki tugmani ikki marta bosish urg'u belgisining o'zini
yozadi. X11'da klaviatura tartibi o'zgarsa (`setxkbmap`, MappingNotify), xarita
qayta o'qiladi.

F11 — to'liq ekran (Wayland: `xdg_toplevel.set_fullscreen`, o'z sarlavhamiz
yashiriladi; X11: EWMH `_NET_WM_STATE_FULLSCREEN`). Raqamli klaviatura (NumLock),
F1–F12 va Insert nomlari ham `KeyboardEvent.key` kabi keladi. Oyna kattalashtirilgan
holda yopilsa, bu eslab qolinadi: keyingi safar kattalashgan holda ochiladi, oddiy
holatga qaytganda esa avvalgi o'lchamini oladi (X11: EWMH `_NET_WM_STATE`, openbox
ostida tekshirilgan; Wayland: `xdg_toplevel.set_maximized`). Eng kichik oyna — 240×240 CSS px
(X11: `WM_NORMAL_HINTS`, Wayland: `set_min_size`). X11'da HiDPI: `NUR_SCALE` berilmasa,
masshtab `GDK_SCALE` yoki ish stolining `Xft.dpi` (RESOURCE_MANAGER, 192 → 2×)
qiymatidan olinadi (Wayland'da kompozitor o'zi xabar qiladi). Qorong'i mavzu ham
tizimdan olinadi (`NUR_DARK` yoki `Options::dark` berilmasa): `GTK_THEME=…:dark`,
KDE `kdeglobals` (`ColorScheme=…Dark`) yoki GNOME `gsettings … color-scheme`.
`Options::icon(svg)` — oyna ikonkasi: kichik SVG (`rect rx`, `circle`, `path`;
`fill`/`stroke`) o'zimizning rasterlagich bilan 16–128 px'ga chiziladi va X11'da
`_NET_WM_ICON` sifatida beriladi (Vazifa web favicon'ining o'zini ishlatadi).

`mix-blend-mode`: multiply, screen, overlay, darken, lighten, color-dodge, color-burn, hard-light, soft-light, difference, exclusion — element avlodlari bilan orqa fonga aralashadi.
`backdrop-filter: blur() saturate()` (dialog orqa foni, appbar "muzli oyna"si)
native'da ham chiziladi: katta xiralik 2× yoki 4× kichraytirilgan holda
hisoblanib, bilinear kattalashtiriladi. `position: sticky` ishlaydi: element eng
yaqin aylanuvchi konteyner (yoki oyna) yuqorisiga yopishadi, ota-element
kontentidan chiqmaydi — Vazifa'ning appbar'i aylantirilganda tepada qoladi. `position: relative`
bilan `top/left/bottom/right` elementni (bolalari bilan) oqimdagi joyidan suradi.
`float: left/right` (`inline-start/end`): blok chetiga yopishadi, keyingi paragraflar qatorlari float atrofida qisqaradi;
`clear: left/right/both`; `display: flow-root` va `overflow: hidden` floatlarni o'z balandligiga oladi.
Ko'p ustunli matn: `column-count`, `column-width` (`columns` qisqa yozuvi), `column-gap` (standart 1em), `column-rule`;
kontent eng past teng balandlikka bo'linadi — paragraflar qatorlari ustunlar orasida uziladi.
Jadvallar (`<table>`, `thead/tbody/tfoot`, `tr`, `td/th` yoki `display: table…`): avtomatik layout —
ustun eni kataklarning min/max kontentidan (bo'sh joy max'ga mutanosib bo'linadi), `colspan`,
`border-spacing` (standart 2px) / `border-collapse: collapse`, katak qator balandligiga cho'ziladi va
kontenti o'rtada; `th` — qalin, markazda; jadval eni (berilmasa) kontentdan.
`rowspan` (oxirgi qator kerak bo'lsa cho'ziladi), `<caption>` (jadval ustida, markazda), `table-layout: fixed`
(ustunlar eni birinchi qatordan), katak `vertical-align: top | middle | bottom`.
`display: grid` — `grid-template-columns` (px/%/`fr`/`auto`, `minmax()`, `repeat(N | auto-fill | auto-fit, …)`),
`gap`, avtomatik joylash, `grid-column` (`span N`, `1 / -1`), `place-items`/`justify-self`/`align-self`
(standart — katakka cho'ziladi). Qatorlar: `grid-template-rows` (px/`fr`/`auto`; `fr` — balandlik
ma'lum bo'lsa), `grid-auto-rows`, `grid-row` (`1 / span 2`), `grid-area: r0 / c0 / r1 / c1`, nomli hududlar (`grid-template-areas: "head head" "nav main"` +
`grid-area: nav`);
bir necha qatorni egallagan element sig'masa, oxirgi `auto` qatori o'sadi.
`grid-template` qisqa yozuvi (`"a a" 40px "b c" 1fr / 100px 1fr`), `grid-auto-flow: dense` (bo'sh kataklar to'ldiriladi).
`font-family` — ro'yxatdan birinchi taniladigan oila: `monospace` (Liberation/DejaVu/Noto Mono),
`serif` (Liberation/DejaVu/Noto Serif) yoki sans; `<code>`, `<kbd>`, `<pre>` — mono (13/16 o'lchamda).
Oila shriftida harf bo'lmasa — asosiy shrift, so'ng zaxiralar. `NUR_FONT_MONO`, `NUR_FONT_SERIF` (va `_BOLD`) bilan almashtiriladi.
`white-space`: `pre` (bo'shliq va qatorlar saqlanadi, o'ralmaydi; `<pre>` — standart), `pre-wrap`,
`pre-line`; `<br>` — qattiq uzilish, bo'sh qatorlar ham balandlik oladi, tab — 8 bo'shliq.
UA uslublari: `h3`–`h6`, `blockquote`, `hr`, `small`, `sub`/`sup`.
`vertical-align: super | sub | <px> | <%>` — matn tayanch chizig'i siljiydi (qator balandligi kengayadi);
`text-indent` (birinchi qator), `word-spacing`, `text-align: justify` (oxirgi qatordan tashqari), `text-transform: uppercase | lowercase | capitalize`; inline-block'lar orasidagi bo'shliq saqlanadi.
Qatorga bo'lish: yumshoq defis (`&shy;`, qator oxirida `-`; `hyphens: none`), `<wbr>`/U+200B, `word-break: break-all`
(`line-break: anywhere`), `text-wrap: balance` (qatorlar teng), `text-align-last`, `tab-size`.
Selektorlar: `:nth-child(an+b)`, `:nth-last-child`, `:nth-of-type`, `:first/last/only-of-type`, `:only-child`,
`:has(.x)` / `:has(> .x)`, `:where()` (aniqligi 0), `:any-link`, `:placeholder-shown`, `:required`/`:optional`,
`:read-only`/`:read-write` — mavzudagi `body:has(.nur-dialog-layer)` ham endi vebdagidek ishlaydi.
Form holatlari: `:valid`/`:invalid` (required, email, url, son/sana oralig'i, `minlength`/`maxlength`; `form`/`fieldset` — ichidagilar bo'yicha), `:in-range`/`:out-of-range`, `:indeterminate`, `:default`; shuningdek `:lang(uz)`, `:dir(rtl)`, `:open`.
`@media`: `min/max-width/height` (px, em), `orientation`, `aspect-ratio`, `hover`/`pointer`, oraliq yozuvi
`(400px < width <= 800px)`, `not`/`only`, `print` (mos kelmaydi), vergul — "yoki"; oyna balandligi o'zgarsa qayta hisoblanadi.
`@supports` (`(xossa: qiymat)`, `not`/`and`/`or`, `selector()`), `@layer` (kaskad qatlamlari: tartib, qatlamsiz — eng
kuchli, `!important` da teskari), ichma-ich CSS (`.card { & > .title {…} .btn {…} @media (…) {…} }`).
Ranglar: `#rgb[a]`, `rgb()`, `hsl()`, `hwb()`, `lab()`/`lch()` (D50), `oklab()`/`oklch()`, `color-mix()`,
barcha 148 nomli rang (katta-kichik harf farqsiz), `currentColor`, `transparent`.
Gradientlar: `linear-gradient` (burchak — deg/turn/rad/grad, `to right`, `to top left` burchakka), `radial-gradient`
(`circle`/`ellipse`, `closest-side`…`farthest-corner`, aniq radius, `at x y`), `conic-gradient` (`from`, `at`), `repeating-*`;
istalgan sondagi to'xtash, ikki o'rinli to'xtash (`red 0 25%`), o'rinsizlari teng taqsimlanadi.
`background-clip: text` va `-webkit-text-fill-color` — gradient (yoki fon rangi) faqat avlodlar matni harflari ichida.
`clip-path`: `circle(r at x y)`, `ellipse(rx ry at x y)`, `inset(t r b l round R)`, `polygon(x y, …)` — element
(foni, ramkasi, bolalari, outline) shakl niqobi ichida chiziladi; ichma-ich kesishlar bilan birlashadi.
`transform-origin` (`top left`, `100% 100%`, px), alohida `translate: x y`, `scale: x [y]`, `rotate: 45deg` xossalari.
Ramka: har tomon rangi (`border-color: a b c d`, `border-left-color`, `border-top-width`…) — tomonlar burchak
diagonali bo'yicha ajraladi, radius bilan ham.
`outline-style: solid | dashed | dotted | double`, `outline-width`, `outline-color` alohida ham.
`scroll-snap-type: x | y | both [mandatory]` + bolalarda `scroll-snap-align: start | center | end` — g'ildirak,
klaviatura, inersiya va gorizontal aylantirish snap nuqtalariga tortiladi (`mandatory` — har harakat keyingi elementga).
`#id` havolasi `:target` ni belgilaydi; `scroll-margin-top` (element) va `scroll-padding-top` (konteyner, masalan yopishqoq sarlavha
ostida) havola va snap to'xtash joyini suradi.
`::before`/`::after` `content`: bir nechta satr, `"\2022 "` kabi escape'lar, `attr(data-x)`, `open-quote`/`close-quote`.
CSS hisoblagichlari: `counter-reset`/`counter-set`/`counter-increment`, `counter(nom, uslub)` va ichma-ich `counters(nom, ".")` — sarlavha raqamlash, ko'p darajali ro'yxatlar.
`li::marker` (rang, shrift, `content: "→ "`) va `::first-letter` (birinchi harf tinish belgilari bilan, alohida uslubda).
Uzunliklarda `calc()` (`+ - * /`, px/%/em/rem/vw/vh aralash), `min()`, `max()`, `clamp()` — foizli bo'lsa ota o'lchami
ma'lum bo'lgach hisoblanadi (`width: clamp(100px, 50%, 300px)`, `min(100%, 600px)`); argumentda `calc` siz ifoda
(`font-size: clamp(1rem, 2vw + 1rem, 2rem)` — suyuq tipografiya).
Brauzer standart uslublari: `<dialog open>` (o'rtada, `open` siz — yashirin), `<q>` qo'shtirnoqlari, `abbr[title]` nuqtali
tagchiziq, `dl/dd`, `fieldset/legend`, `address`, `center`; `width: fit-content | max-content | min-content`.
Ro'yxat markerlari: `disc`, `circle`, `square`, `decimal`, `decimal-leading-zero`, `lower/upper-alpha`, `lower/upper-roman`,
`lower-greek`; `<ol type="a|A|i|I">`, `start`, `reversed`, `<li value>`.
Fon rasmi: `background-image: url(rasm.png | .jpg | data:…;base64,…)`, `background-size: cover | contain | <px>`,
`background-position`, `background-repeat` (`repeat`, `no-repeat`, `repeat-x/y`) — plitkalar quti ichida, radius bilan kesiladi.
Havolalar `<a href>`: standart ko'k rang, tag chiziq va qo'l kursori; `http(s)://`, `mailto:`, `tel:`
— tizim dasturida ochiladi (`xdg-open` / `open`), `#id` — nishon element aylantirib ko'rsatiladi.
Matn ichidagi inline elementlar (`<a>`, `<span onclick>`) o'z bo'laklari bo'yicha bosiladi.
`<details>`/`<summary>`: yopiqda faqat `summary` (▸/▾ belgisi, `list-style: none` bilan yo'qoladi),
bosilsa (yoki fokusda Enter/Space) `open` almashadi va `toggle` hodisasi keladi. `<progress value max>` (10em × 1em, `accent-color`)
va `<meter min max low high optimum>` (5em × 1em; optimum hududida yashil, qo'shnida sariq, uzoqda qizil).
`font-style: italic` (`<em>`, `<i>`) — kursiv shrift yuklanmaydi, harf konturi ~11° egiladi
(sintetik oblique, keshda alohida). `text-shadow` — siljish, rang va xiralik (harflar bitta
niqobga yig'ilib xiralashtiriladi).
Inline elementlar foni (`<mark>`, `code { background; padding; border-radius }`) qator bo'yicha
chiziladi, gorizontal padding/margin matnni suradi; qator faqat bo'sh joyda uziladi
(`yyy<b>zzz</b>` — bitta so'z).
`appearance: none` bo'lmagan `<input type=checkbox|radio>` brauzerdagidek chiziladi (13×13,
belgilanganda `accent-color` foni va oq belgi/nuqta); `accent-color` slayderga ham,
`caret-color` matn kursoriga ham ta'sir qiladi.
`filter: grayscale() sepia() saturate() brightness() contrast() invert() hue-rotate() opacity()`
— bitta 3×4 rang matritsasiga yig'iladi va element (avlodlari bilan) chizgan piksellarga qo'llanadi;
`blur()` — element qatlami (premultiplied) xiralashtiriladi, `drop-shadow()` — element shakli
(alfa niqobi) bo'yicha soya element ostiga chiziladi.
Ro'yxatlar: `<ul>` — `•` (ichma-ich — `◦`), `<ol>` — `1.` (`start`, `<li value>`),
`list-style(-type)`: `none / disc / circle / square / decimal`; marker birinchi qator tayanch chizig'ida.
`border-style: dashed / dotted` (bir xil qalinlikdagi ramka; yumaloq burchaklarda ham) va
foizli `border-radius` (`50%` — doira, qutining kichik tomonidan).
`-webkit-line-clamp: N` — N qatordan keyin `…` bilan kesiladi; `aspect-ratio` (`16 / 9`) —
balandlik kenglikdan; `order` — flex/grid bolalari tartibi.
`@container [nom] (shart)` — konteyner so'rovlari: `container-type: inline-size | size`, `container-name`, `container: nom / tur`;
shart (`min-width`, `width < 400px`, `orientation`…) eng yaqin mos konteynerning oxirgi kontent o'lchamiga qarab tekshiriladi,
o'lcham o'zgarsa kadr darhol qayta hisoblanadi (CSS nesting ichida ham).
Konteyner birliklari: `cqw`/`cqi`, `cqh`/`cqb`, `cqmin`/`cqmax` (eng yaqin konteyner kontentiga nisbatan), shuningdek `vmin`/`vmax`.
`list-style-position: inside` (marker birinchi qatorda matn bilan), `text-underline-offset`, `scrollbar-color: tutqich trek` va `scrollbar-width: thin`.
`grid-auto-flow: column` (elementlar ustun bo'yicha, yangi ustunlar `grid-auto-columns` o'lchamida qo'shiladi).
`font-variant: small-caps` / `font-variant-caps: all-small-caps` — kichik harflar kichraytirilgan bosh harflar bilan.
`-webkit-text-stroke: 2px rang` (`-width`, `-color`) — harf chegaralari bo'ylab chiziq; `color: transparent` bilan ichi bo'sh matn.
`column-span: all` — ko'p ustunli konteynerda to'liq enli element (ustunlar undan oldin va keyin alohida muvozanatlanadi, `column-rule` bo'laklarda).
`break-inside: avoid` (ustunlar orasida bo'linmaydi), `break-before/after: column` — majburiy ustun uzilishi; bo'sh bloklar ham to'g'ri ko'chiriladi.
`background-clip: padding-box | content-box` va `background-origin` (shuningdek `background` qisqa yozuvida: birinchi quti — origin, ikkinchisi — clip).
`border-image: linear-gradient(...) 1` — chegara maydoni gradient bilan (`border-image-source`).
`@scope (ildiz) to (chegara) { ... }` — qoidalar faqat ildiz ichida (chegara va uning ichidan tashqari); `:scope` — ildizning o'zi.
`@starting-style { ... }` — element birinchi paydo bo'lganda (yoki `display: none`dan chiqqanda) `transition` shu uslubdan boshlanadi.
`@font-face { font-family; src: url(fayl.ttf); font-weight }` — fayldan shrift oilasi (TrueType/OpenType; qalin varianti alohida qoida bilan), `font-family` nomi bilan tanlanadi.
`@property --nom { inherits; initial-value }` — ro'yxatdan o'tgan maxsus xossalar: boshlang'ich qiymat va `inherits: false` (bolalarga o'tmaydi).
`text-emphasis: filled circle rang` (`-style`, `-color`, `-position: under`; `"*"` kabi matnli belgi) — har bir harf ustida/ostida belgi.
`background-attachment: fixed` (va `background` qisqa yozuvida `fixed`) — gradient/rasm ko'rinish oynasiga bog'langan, aylantirganda qimirlamaydi.
Bir nechta fon qatlami: `background: gradient1, gradient2, rang` / `background-image: a, b` — birinchisi eng ustida, rang eng ostida.
`background-blend-mode: multiply, screen…` — fon qatlamlari (va `background-color`) bir-biri bilan aralashadi; alohida berilgan `background-color` gradient ostida ham chiziladi.
`zoom: 2` / `zoom: 50%` — element va avlodlarining mutlaq uzunliklari (px, rem, shrift o'lchami) kattalashadi, ichma-ich ko'paytiriladi.
CSS anchor positioning: `anchor-name: --a`, `position-anchor: --a`, `top: anchor(bottom)` / `calc(anchor(--a right) + 4px)`, `position-area: top | bottom center | right span-bottom…` — tooltip va menyular langar element yonida.
`position-try-fallbacks: flip-block, flip-inline` — oynaga sig'masa qarama-qarshi tomonga o'tadi; `width: anchor-size(width)` — langar o'lchami.
`animation`: `infinite` / takrorlar soni, `alternate` / `reverse`, `forwards` / `backwards` / `both`, `paused`, shuningdek alohida `animation-name`, `-duration`, `-delay`, `-timing-function`, `-iteration-count`, `-direction`, `-fill-mode`, `-play-state`.
Animatsiya/`transition` qilinadigan xossalar kengaydi: `top/right/bottom/left`, `border-radius`, `max-width/height`, `margin*`, `padding*`, alohida `scale`/`rotate`.
Bir nechta animatsiya: `animation: a 1s, b 2s infinite` — har biri o'z vaqti bilan, keyingisi oldingisi ustidan.
Scroll-driven animatsiyalar: `animation-timeline: scroll() | scroll(root) | scroll(self) | view()` — kalit kadrlar vaqt o'rniga aylantirish ulushi bo'yicha (o'qish progress chizig'i, paydo bo'lish effektlari).
Ranglar: `light-dark(och, to'q)` (joriy mavzuga qarab), nisbiy ranglar `rgb(from var(--c) r g b / 50%)`, `hsl(from red h s calc(l - 20))`.
`field-sizing: content` — `input`/`textarea` qiymatiga qarab kengayadi (textarea qatorlar soni bo'yicha o'sadi).
`quotes: '«' '»' '„' '“'` — `<q>` va `open-quote`/`close-quote` qo'shtirnoqlari, ichma-ich darajalar bo'yicha.
`list-style-image` — `li` markeri o'rnida rasm yoki gradient.
`::first-letter { initial-letter: 3 }` — bosh harf (drop cap) N qatorga cho'kadi, matn uning yonidan oqadi.
`image-rendering: pixelated | crisp-edges` — rasm eng yaqin piksel bo'yicha kattalashadi.
`content-visibility: hidden` — element ichidagi tarkib chizilmaydi va joy olmaydi.
`white-space-collapse: preserve | preserve-breaks` — bo'shliq va qator uzilishlarini saqlash.
`overscroll-behavior: contain` — ichki aylanuvchi chetiga yetganda g'ildirak otaga o'tadi (zanjir); `contain` buni to'xtatadi.
`text-box: trim-both cap alphabetic` (`text-box-trim`) — birinchi qator tepasi bosh harfgacha, oxirgisi tayanch chiziqqacha qisqaradi.
`shape-outside: circle() | ellipse()` — float atrofida matn aylana/ellips bo'ylab oqadi.
`hanging-punctuation: first` — paragraf boshidagi ochuvchi qo'shtirnoq yoki qavs chetdan tashqariga osiladi.
`round(up, 101px, 25px)`, `mod()`, `rem()`, `abs()`, `hypot()`, `env(safe-area-inset-*, zaxira)` — CSS matematik funksiyalari.
`image-set(url(a.png) 1x, url(b.png) 2x)` — eng yuqori zichlikdagi rasm tanlanadi.
`::first-line` — paragrafning birinchi qatori alohida uslubda (rang, shrift o'lchami, qalinlik, harf oralig'i); qator uzilishi shu uslub bilan hisoblanadi.
`text-underline-position: under` — tagchiziq pastki osma harflardan pastda.
`@counter-style nom { system; symbols; prefix; suffix }` va `list-style: '→ '` — maxsus ro'yxat markerlari (cyclic, numeric, alphabetic, symbolic, fixed).
`popover` atributi, `popovertarget` tugmasi va `:popover-open` — o'rtada ochiladigan oyna, tashqariga bosilsa yopiladi.
`[popover]::backdrop` — ochiq popover orqasida butun oynani qoplovchi fon; `Escape` ochiq popoverlarni yopadi.
`text-wrap: pretty` — paragraf oxirgi qatorida yolg'iz so'z qolmasligi uchun qatorlar biroz torroq teriladi.
`corner-shape: bevel | notch | scoop | squircle | square` — `border-radius` burchaklari kesik, botiq yoki superellips shaklida (fon, chegara va soyada).
`contain-intrinsic-size` — `content-visibility: hidden` elementining o'lcham o'rinbosari.
`mask-size`, `mask-position`, `mask-repeat` (va `mask: url() right bottom / 16px repeat-x` qisqa yozuvi) — ikonka niqobi o'lchami, joyi va takrorlanishi.
`box-decoration-break: clone` — qatorlarga bo'lingan inline element har qatorda to'liq quti (padding va radius bilan); standart `slice` da radius faqat boshi va oxirida.
`interpolate-size: allow-keywords` — `height: 0` ↔ `height: auto` o'tishi silliq animatsiya bo'ladi (akkordeon); `auto` qiymati oldingi kadr layoutidan olinadi.
`animation-range: entry 10% exit 90%` (`cover`, `contain`, `entry`, `exit`, `*-crossing`; `-start`/`-end` alohida) — `view()` vaqt chizig'ining qaysi bo'lagida animatsiya o'ynashi.
`transition: opacity .3s, display .3s allow-discrete` (`transition-behavior`) — `display: none` bo'lganda element o'tishlar tugaguncha ko'rinib turadi (chiqish animatsiyasi; kirish — `@starting-style`).
`grid-template-columns: subgrid` — ichki grid ota grid ustun treklaridan foydalanadi (qatorlar bo'ylab ustunlar tekislanadi; `auto` treklar ichki elementlardan o'lchanadi). Qatorlar uchun subgrid hali yo'q.
`font-variant-numeric: tabular-nums` — raqamlar bir xil enda (jadval va taymerlar uchun); `font-kerning: none` — kerning o'chiriladi.
`<ruby>asos<rt>izoh</rt></ruby>` — izoh kichik shriftda asos ustida, markazda; `<rp>` yashirin; asos matni qator tayanch chizig'ida.
`align-content` (`place-content`): ko'p qatorli (`flex-wrap`) konteynerda qatorlar — `normal`/`stretch` (teng cho'ziladi),
`start`, `center`, `end`, `space-between/around/evenly`; gridda `justify-content` ustun, `align-content` qator treklarini tekislaydi.
Matn ichidagi atomlar: paragrafdagi `inline-block`, rasm, `input`, `button` qatorga so'z kabi
teriladi — tayanch chizig'i ichidagi birinchi matn qatoriniki (rasmda — pastki chet),
`vertical-align: middle` ham bor; qator balandligi atomga qarab o'sadi.
`display: inline-block / inline-flex / inline-grid` — kenglik kontentdan (shrink-to-fit),
blok ichidagi qo'shni inline-block'lar bir qatorga teriladi, sig'masa keyingisiga
o'tadi (`text-align` va RTL hisobga olinadi).
`text-decoration` — `underline`, `overline`, `line-through` (qisqa yozuvda qalinlik
va rang bilan, yoki `-line`/`-thickness`/`-color`/`-style` alohida); uslublar: `solid`, `double`, `dotted`, `dashed`,
`wavy`; `<u>`, `<s>`, `<del>` standart chiziqli.
`NUR_REDUCED_MOTION=1` — `@media (prefers-reduced-motion: reduce)` qoidalari
ishlaydi (animatsiya va o'tishlar o'chadi, silliq aylantirish ham). `user-select: none`
matni sahifa belgilashiga (Ctrl+A, sudrash) kirmaydi. `resize: vertical` textarea'ning
o'ng past burchagida tutqich chiziladi: sudralsa, brauzerdagidek inline `height`
yoziladi (kursor ↕, fokus o'zgarmaydi).

Gorizontal aylantirish: `overflow-x: auto` elementlar Shift + g'ildirak, gorizontal
g'ildirak (X11 6/7 tugmalari) va touchpad (Wayland 1-o'q) bilan suriladi. Tab bilan
fokus o'tganda element ko'rinishga olib kelinadi (`scrollIntoView` "nearest" kabi —
ham vertikal, ham gorizontal). Gorizontal aylanuvchilarda pastki chetda ham ingichka chiziq
chiziladi (sudrash, trekni bosish); `scrollbar-width: none` chiziqni yashiradi.

Wayland touchpad: barmoq bilan aylantirish aniq piksellarda va silliqlashsiz
(`axis_source`), barmoqlar uzilganda (`axis_stop`) oxirgi ~100 ms tezligi bilan
inersiya davom etadi va sekinlashadi (τ = 325 ms); bosish yoki yangi harakat uni
to'xtatadi. `prefers-reduced-motion` da inersiya yo'q.

Animatsiyalar mavzu CSS'idan o'qiladi: `@keyframes` (sahifa, menyu, dialog, pastki
panel, snackbar kirishi) va `transition` (fon/matn/chegara rangi, shaffoflik,
`translate`, kenglik/balandlik), `cubic-bezier` vaqt funksiyalari bilan. Shaffoflik
brauzerdagidek guruhga qo'llanadi. Animatsiya paytida oyna ~60 kadr/s ga intiladi;
xiralashgan soyalar keshlanadi.

Matn maydonlarida kursor: ←/→, Home/End, Ctrl+←/→ (so'z bo'yicha), Backspace/Delete
(Ctrl bilan — butun so'z), sichqoncha bilan bosilgan joyga kursor qo'yish.
Kursor 530 ms da miltillaydi, yozish va siljishda darhol yonadi; 10 s harakatsizlikdan
keyin yonib qoladi (ortiqcha qayta chizishsiz — GTK odaticha).
Belgilash: Shift+strelkalar/Home/End, Ctrl+A, sichqoncha bilan sudrash, ikki marta
bosish — so'z, uch marta — hammasi (rangi `::selection` dan). Ctrl+Z / Ctrl+Y (Ctrl+Shift+Z) —
bekor qilish va qaytarish: ketma-ket yozilgan harflar bitta qadam (bo'shliq yoki 1 s
to'xtalish yangi qadam boshlaydi), kursor va belgilash ham tiklanadi; ilova qiymatni
o'zi o'zgartirsa, eski tarix tashlanadi. Ctrl+C/X/V tizim buferi
(X11 `CLIPBOARD`, Wayland `wl_data_device`) bilan ishlaydi: boshqa dasturlarga nusxalash va ulardan qo'yish.
Belgilangan matn avtomatik `PRIMARY` bo'ladi (X11 va Wayland
`zwp_primary_selection`), o'rta tugma uni bosilgan joyga qo'yadi — Linux odaticha.
Sahifadagi oddiy matnni ham sichqoncha bilan belgilash mumkin (brauzerdagidek): sudrash,
ikki marta bosish — so'z, uch marta — paragraf, Shift+bosish — kengaytirish (matn
maydonlarida ham), Ctrl+A — butun sahifa; sudrab belgilashda ko'rsatkich oyna yoki
maydon chetidan chiqsa, u o'zi aylanadi (uzoqlashgan sari tezroq); Ctrl+C, PRIMARY
va o'ng tugma menyusi (Nusxalash) uni nusxalaydi. Qatorlar bo'shliq, paragraflar yangi
qator bilan qo'shiladi. Tugma, havola va bosiladigan qatorlar (`cursor: pointer`) matni
belgilanmaydi; matn ustida kursor I shaklida bo'ladi.
O'ng tugma matn maydonida kontekst menyusini ochadi: Kesish, Nusxalash, Qo'yish,
Hammasini belgilash (o'ngda qisqa tugmalari). Belgilash bo'lmasa yoki parol maydonida
kesish/nusxalash o'chirilgan; belgilangan joydan tashqarida bosilsa kursor o'sha yerga
o'tadi. Menyu klaviatura bilan ham boshqariladi (↑/↓, Enter, Escape).

Aylantirish silliq (g'ildirak qadamlari qo'shilib, ~55 ms da so'nadi; `NUR_NO_SMOOTH=1`
o'chiradi). Klaviatura: ↑/↓ — 40 px, Bo'shliq / Shift+Bo'shliq va PageDown/PageUp —
sahifa, Home/End — boshi/oxiri (fokus matn maydonida emas va element tugmalarni o'zi
ishlatmasa — masalan, yorliqlar yoki tartiblash tutqichi).

Masshtab brauzerdagidek: Ctrl+= / Ctrl+- / Ctrl+0 (raqamlar paneli ham) va Ctrl+g'ildirak,
50%–300% bosqichlari; sahifa yangi kenglikka qayta joylashadi, tanlov saqlanib qoladi
(`nur-zoom`). Oyna o'lchami ham yopilganda eslab qolinadi va keyingi safar shu
o'lchamda ochiladi (`nur-window`).

Sichqonchaning yon tugmalari (X11 8/9, Wayland `BTN_SIDE`/`BTN_EXTRA`) brauzerdagidek
tarixda orqaga va oldinga o'tadi: `Navigator` oldinga o'tilgan nomli sahifani qayta quradi.

`<input type=date>` (`TextField::date`) bosilganda yoki ↓ bilan sana tanlagich ochiladi:
oy jadvali (dushanbadan), ‹ › bilan oylar, bugungi kun halqada, tanlangani to'ldirilgan;
"Bugun" va "Tozalash" tugmalari. Klaviatura: strelkalar — kun/hafta, PageUp/PageDown —
oy (Shift bilan — yil), Home/End, Enter — tanlash, Escape — yopish. Bo'sh maydonda
`yyyy-oo-kk` ko'rsatiladi; qiymatni qo'lda yozish ham mumkin.

`title` atributli element (masalan, `IconButton::tooltip`) ustida sichqoncha ~600 ms
tursa, ostida kichik maslahat yorlig'i chiqadi (joy bo'lmasa — ustida, oyna ichida
qoladi; qorong'i mavzuda och rangli). Chiqib ketish, g'ildirak yoki bosish uni
yashiradi; bosilgan tugmada sichqoncha boshqa joyga o'tmaguncha qayta chiqmaydi.

`::before`/`::after` (`content` bilan) va `transform: translate/scale/rotate/skew` ham ishlaydi
(aylantirilgan qatlam matn va soyasi bilan birga aylanadi):
masalan, faol yorliq ostidagi chiziq `scaleX` bilan o'sib chiqadi, tugma bosilganda
biroz kichrayadi.

`<input type=range>` (`Slider`) tutqichi sichqoncha bilan sudraladi, klaviaturada
←/→ (qadam), PageUp/PageDown (10%), Home/End bilan boshqariladi; trek va tutqich
`::-webkit-slider-runnable-track`/`::-webkit-slider-thumb` uslublaridan chiziladi.

Asosiy shriftda yo'q belgilar zaxira shriftlardan olinadi (DejaVu, FreeSans, Noto Color
Emoji, WenQuanYi — qaysi biri tizimda bo'lsa; har biri birinchi kerak bo'lganda o'qiladi).
Rangli emoji — shrift ichidagi PNG rasmlar: o'zimizning inflate va PNG o'quvchimiz bilan
ochiladi va o'lchamga moslab kichraytiriladi. Odatda rangli belgilar (`😀`, `✅`, `⭐`) va
`U+FE0F` dan oldingilari (`❤️`) rangli, qolganlari (`★`, `✓`) — matn rangida.
Emoji ketma-ketliklari shriftning GSUB (`ccmp`) jadvali bo'yicha bitta rasmga
birlashadi: oilalar (👨‍👩‍👧), bayroqlar (🇺🇿, 🏳️‍🌈, teg-bayroqlar), teri rangi (👍🏽),
tugmalar (1️⃣). Kursor bunday emojini bitta belgidek aylanib o'tadi.
Oddiy shriftlarda GPOS jadvali o'qiladi: `kern` — juftlik masofalari (`AV`, `To`, `Ta`
zichroq), `mark` — diakritik belgilar langar nuqtalari bo'yicha o'z harfiga ulanadi
(`ñ`, birikuvchi `e\u{301}`, arab harakatlari). `line-height: normal` va birliksiz
qiymatlar brauzerdagidek bolaning shrift o'lchamiga ko'paytirilib meros qilinadi.

O'ngdan chapga yozuvlar (arab, ibroniy, fors) — Unicode bidi algoritmi bo'yicha: so'zlar
o'ngdan chapga, ular ichidagi raqamlar va lotin so'zlar chapdan o'ngga, qavslar ko'zgu
aksida va juft bo'lib. Arab harflari qo'shnilariga qarab bosh/o'rta/oxirgi shaklda
ulanadi, lam-alif — bitta belgi. Kursor va belgilash RTL matnda ham ishlaydi.
`direction: rtl` (yoki `dir="rtl"` atributi) butun blokni o'ngdan chapga qiladi: matn
o'ngdan boshlanadi (`text-align: start/end` yo'nalishga bog'liq, `left/right` — yo'q),
qatordagi bo'laklar o'ngdan tiziladi, flex qatori ko'zgu aksida, bloklar va matn
maydonlari o'ngga tekislanadi.
Mantiqiy xossalar (`margin-inline-start`, `padding-block-end`, `inset-inline-end`,
`border-inline-start`, `block-size`, `max-inline-size` …) yo'nalishga qarab jismoniy
tomonlarga aylanadi.

![](docs/native-emoji.png)

Kontenti sig'maydigan elementlar (`overflow: auto|scroll` va sahifaning o'zi) o'ng
chetida ingichka ustki aylantirish chizig'i bilan chiziladi: tutqich fonga qarab och
yoki to'q, sichqoncha ustiga kelganda kengayadi. Tutqichni sudrash mumkin, trekning
bo'sh joyini bosish bir sahifa (ko'rinishning 90%) aylantiradi.

Tezlik: Vazifa bosh sahifasi (420×760, 2× zichlik — 840×1520 piksel) bir kadrda ~8 ms
(`cargo run --release -p vazifa-native --example bench`). To'rtburchak va yumaloq
to'rtburchaklar (fonlar, ramkalar, kesish niqoblari) rasterlashsiz, qatorma-qator
analitik to'ldiriladi: ichki qism bir rangda, faqat chetlari aralashtiriladi. Soyaning
shaffofsiz fon ostida qoladigan o'rtasi chizilmaydi. Release'da `nur-native` uchun
`opt-level = 3` (wasm paketlari hajm uchun `"z"` bilan qoladi).

**Hozircha yo'q** (prototip):
murakkab matn (lotin ligaturalari, hind yozuvlari);
har kadrda to'liq qayta uslub, layout va chizish (o'zgargan qismni chizish yo'q).

## Sifat

- `cargo test --workspace`: reaktiv yadro, ko'rinish/ro'yxat algoritmlari, ilova
  mantig'i, har bir widget va to'liq UI stsenariylari (qo'shish, tahrirlash, o'chirish +
  qaytarish, filtr, mavzu, saqlash, sahifalar orasida o'tish, dialoglar). Mock backend
  taymerlarni soxta vaqt bilan, brauzer tarixini esa "Orqaga"/"Oldinga"/manzil
  satri bilan simulyatsiya qiladi.
  Xotira oqishi ham tekshiriladi: 200+ amaldan keyin tugunlar, ishlovchilar va
  signallar soni boshlang'ich holatga qaytadi.
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- CI: `.github/workflows/ci.yml`.
