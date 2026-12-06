//! README dagi misollar haqiqatan kompilyatsiya bo'lishi va ishlashini tekshiradi.

use nur::prelude::*;
fn app() -> impl Widget {
    let count = signal(0);
    Scaffold::new()
        .app_bar(AppBar::new().title(Text::new("Hisoblagich")))
        .body(Center::new(
            Column::new()
                .spacing(16)
                .cross_axis(CrossAxisAlignment::Center)
                .children((
                    Text::new(move || format!("Hisob: {}", count.get())).headline(),
                    Row::new().spacing(8).children((
                        OutlinedButton::new("−1").on_pressed(move || count.update(|n| *n -= 1)),
                        FilledButton::new("+1")
                            .icon(Icons::ADD)
                            .on_pressed(move || count.update(|n| *n += 1)),
                    )),
                    Show::when(
                        move || count.get() > 10,
                        || Chip::new("Katta son!").primary(),
                    ),
                )),
        ))
}
struct Greeting {
    name: String,
}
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
#[test]
fn readme() {
    let dom = nur::mock::MockBackend::install();
    nur::mount("#app", app).unwrap();
    dom.click(dom.by_text("+1").unwrap());
    assert!(dom.html().contains("Hisob: 1"));
    let _ = Greeting { name: "a".into() }.into_view();
}
