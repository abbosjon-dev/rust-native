use nur::mock::MockBackend;
use nur::prelude::*;

fn items_text(dom: &MockBackend) -> Vec<String> {
    dom.by_tag("li").into_iter().map(|n| dom.text(n)).collect()
}

#[test]
fn each_reorders_inserts_and_removes_with_stable_nodes() {
    let dom = MockBackend::install();
    let list = signal(Vec::<u32>::new());
    let built = signal(0u32);
    nur::mount("#app", move || {
        el("ul").child(nur::each(
            move || list.get(),
            |n| *n,
            move |n| {
                built.update(|b| *b += 1);
                el("li").child(n.to_string())
            },
        ))
    });

    list.set(vec![1, 2, 3, 4]);
    assert_eq!(items_text(&dom), ["1", "2", "3", "4"]);
    let first_li = dom.by_tag("li")[0];

    list.set(vec![4, 3, 2, 1]);
    assert_eq!(items_text(&dom), ["4", "3", "2", "1"]);
    assert_eq!(built.get_untracked(), 4, "ko'chirish qayta qurmaydi");
    assert_eq!(dom.by_tag("li")[3], first_li, "tugun saqlanadi");

    list.set(vec![4, 9, 2]);
    assert_eq!(items_text(&dom), ["4", "9", "2"]);
    assert_eq!(built.get_untracked(), 5);

    let live = dom.live_nodes();
    list.set(vec![]);
    list.set(vec![4, 9, 2]);
    assert_eq!(dom.live_nodes(), live);
}

#[test]
fn show_switches_and_cleans_up() {
    let dom = MockBackend::install();
    let on = signal(false);
    nur::mount("#app", move || {
        Show::when(move || on.get(), || Text::new("HA")).otherwise(|| Text::new("YO'Q"))
    });
    assert!(dom.html().contains("YO'Q"));
    let live = dom.live_nodes();
    for _ in 0..10 {
        on.update(|v| *v = !*v);
    }
    assert!(dom.html().contains("YO'Q") && !dom.html().contains(">HA<"));
    assert_eq!(dom.live_nodes(), live);
}

#[test]
fn layout_widgets_render_expected_styles() {
    let dom = MockBackend::install();
    nur::mount("#app", || {
        Column::new()
            .spacing(12)
            .main_axis(MainAxisAlignment::Center)
            .children((
                Padding::new(EdgeInsets::symmetric(16, 8), Text::new("a")),
                Row::new().wrap().children([Text::new("b"), Text::new("c")]),
                SizedBox::height(20),
                Expanded::new(Text::new("d")).flex(2),
            ))
    });
    let col = dom.by_class("nur-flex")[0];
    assert_eq!(
        dom.style_of(col, "flex-direction").as_deref(),
        Some("column")
    );
    assert_eq!(dom.style_of(col, "gap").as_deref(), Some("12px"));
    assert_eq!(
        dom.style_of(col, "justify-content").as_deref(),
        Some("center")
    );
    assert_eq!(dom.style_of(col, "align-items").as_deref(), Some("stretch"));
    let pad = dom.by_class("nur-box")[0];
    assert_eq!(
        dom.style_of(pad, "padding").as_deref(),
        Some("8px 16px 8px 16px")
    );
    let row = dom.by_class("nur-flex")[1];
    assert_eq!(dom.style_of(row, "flex-wrap").as_deref(), Some("wrap"));
    assert_eq!(dom.text(dom.root()), "abcd");
    let expanded = dom.by_class("nur-expanded")[0];
    assert_eq!(dom.style_of(expanded, "flex-grow").as_deref(), Some("2"));
}

#[test]
fn reactive_text_and_strikethrough() {
    let dom = MockBackend::install();
    let n = signal(1);
    nur::mount("#app", move || {
        Text::new(move || format!("n = {}", n.get()))
            .title()
            .strikethrough(move || n.get() > 5)
    });
    let t = dom.by_class("nur-text")[0];
    assert_eq!(dom.text(t), "n = 1");
    assert!(!dom.attr(t, "class").unwrap().contains("strike"));
    n.set(10);
    assert_eq!(dom.text(t), "n = 10");
    assert!(dom.attr(t, "class").unwrap().contains("nur-text--strike"));
}

#[test]
fn text_field_binding_submit_and_error() {
    let dom = MockBackend::install();
    let value = signal(String::from("salom"));
    let submitted = signal(String::new());
    let error = signal(None::<String>);
    nur::mount("#app", move || {
        TextField::new(value)
            .label("Ism")
            .hint("Yozing")
            .error(move || error.get())
            .on_submitted(move |v| submitted.set(v))
    });
    let input = dom.by_class("nur-field__input")[0];
    assert_eq!(dom.prop(input, "value").as_deref(), Some("salom"));
    assert_eq!(dom.attr(input, "placeholder").as_deref(), Some("Yozing"));
    dom.input(input, "dunyo");
    assert_eq!(value.get_untracked(), "dunyo");
    dom.key(input, "Enter");
    assert_eq!(submitted.get_untracked(), "dunyo");

    assert!(dom.by_class("nur-field__error").is_empty());
    error.set(Some("Xato!".into()));
    assert_eq!(dom.text(dom.by_class("nur-field__error")[0]), "Xato!");
    let field = dom.by_class("nur-field")[0];
    assert!(dom.attr(field, "class").unwrap().contains("has-error"));
}

#[test]
fn buttons_without_handler_are_disabled() {
    let dom = MockBackend::install();
    let clicks = signal(0);
    let enabled = signal(true);
    nur::mount("#app", move || {
        Row::new().children((
            FilledButton::new("Bor")
                .icon(Icons::ADD)
                .enabled(move || enabled.get())
                .on_pressed(move || clicks.update(|c| *c += 1)),
            TextButton::new("Yo'q"),
            IconButton::new(Icons::DELETE).tooltip("O'chirish"),
        ))
    });
    let buttons = dom.by_tag("button");
    assert_eq!(dom.prop(buttons[1], "disabled").as_deref(), Some("true"));
    assert_eq!(
        dom.attr(buttons[2], "aria-label").as_deref(),
        Some("O'chirish")
    );
    dom.click(buttons[0]);
    assert_eq!(clicks.get_untracked(), 1);
    enabled.set(false);
    assert_eq!(dom.prop(buttons[0], "disabled").as_deref(), Some("true"));
    assert!(dom.html().contains("nur-icon"));
}

#[test]
fn checkbox_switch_and_segmented() {
    let dom = MockBackend::install();
    let done = signal(false);
    let tab = signal(1u8);
    nur::mount("#app", move || {
        Column::new().children((
            Checkbox::new(move || done.get()).on_changed(move |v| done.set(v)),
            Switch::new(move || done.get()).on_changed(move |v| done.set(v)),
            SegmentedButton::new(tab)
                .segment(1, "Bir")
                .segment(2, "Ikki"),
        ))
    });
    dom.toggle(dom.by_class("nur-checkbox")[0]);
    assert!(done.get_untracked());
    let switch = dom.by_class("nur-switch")[0];
    assert_eq!(dom.prop(switch, "checked").as_deref(), Some("true"));
    assert_eq!(dom.attr(switch, "role").as_deref(), Some("switch"));

    dom.click(dom.by_text("Ikki").unwrap());
    assert_eq!(tab.get_untracked(), 2);
    let active = dom.by_class("is-active");
    assert_eq!(active.len(), 1);
    assert_eq!(dom.text(active[0]), "Ikki");
}

struct Greeting {
    name: &'static str,
}

impl StatelessWidget for Greeting {
    fn build(self) -> impl Widget {
        Text::new(format!("Salom, {}!", self.name)).headline()
    }
}

#[test]
fn stateless_widget_and_scaffold() {
    let dom = MockBackend::install();
    let mode = signal(ThemeMode::Dark);
    nur::mount("#app", move || {
        Scaffold::new()
            .theme_mode(mode)
            .app_bar(
                AppBar::new()
                    .title(Text::new("Sarlavha"))
                    .actions((IconButton::new(Icons::MENU).tooltip("Menyu"),)),
            )
            .body(Card::new().child(Greeting { name: "Nur" }))
    });
    assert!(dom.html().contains("Salom, Nur!"));
    let root = dom.by_class("nur-root")[0];
    assert_eq!(dom.attr(root, "data-theme").as_deref(), Some("dark"));
    mode.set(ThemeMode::Light);
    assert_eq!(dom.attr(root, "data-theme").as_deref(), Some("light"));
    assert_eq!(dom.by_tag("header").len(), 1);
}

#[test]
fn snackbar_shows_runs_action_and_auto_hides() {
    let dom = MockBackend::install();
    let undone = signal(false);
    nur::mount("#app", move || {
        let messenger = Messenger::of();
        Scaffold::new().body(FilledButton::new("O'chir").on_pressed(move || {
            messenger
                .show(SnackBar::new("O'chirildi").action("Qaytarish", move || undone.set(true)));
        }))
    });
    let button = dom.by_text("O'chir").unwrap();

    dom.click(button);
    assert_eq!(dom.by_class("nur-snackbar").len(), 1);
    dom.advance(3999);
    assert_eq!(dom.by_class("nur-snackbar").len(), 1);
    dom.advance(1);
    assert!(
        dom.by_class("nur-snackbar").is_empty(),
        "4 soniyadan keyin yo'qoladi"
    );

    dom.click(button);
    dom.click(dom.by_text("Qaytarish").unwrap());
    assert!(undone.get_untracked());
    assert!(dom.by_class("nur-snackbar").is_empty());

    // Yangi xabar eskisining taymerini "meros" qilib olmaydi.
    dom.click(button);
    dom.advance(3000);
    dom.click(button);
    dom.advance(1500);
    assert_eq!(dom.by_class("nur-snackbar").len(), 1);
}

#[test]
fn list_view_builder() {
    let dom = MockBackend::install();
    let items = signal(vec!["a", "b"]);
    nur::mount("#app", move || {
        ListView::builder(
            move || items.get(),
            |s| *s,
            |s| ListTile::new().title(Text::new(s)),
        )
    });
    assert_eq!(dom.by_class("nur-tile").len(), 2);
    items.update(|v| v.push("c"));
    assert_eq!(dom.by_class("nur-tile").len(), 3);
}

#[test]
fn html_is_escaped() {
    let dom = MockBackend::install();
    nur::mount("#app", || el("p").attr("title", "\"<>").child("<script>&"));
    assert!(
        dom.html()
            .contains("<p title=\"&quot;&lt;&gt;\">&lt;script&gt;&amp;</p>")
    );
}

#[test]
fn missing_root_is_reported_not_panicking() {
    let dom = MockBackend::install();
    assert!(nur::mount("#yoq", || Text::new("x")).is_none());
    assert!(dom.logs()[0].1.contains("topilmadi"));
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Size {
    S,
    M,
    L,
}

#[test]
fn dropdown_selects_by_index_and_follows_signal() {
    let dom = MockBackend::install();
    let size = signal(Size::M);
    let changes = signal(0u32);
    nur::mount("#app", move || {
        DropdownButton::new(size)
            .label("O'lcham")
            .items([(Size::S, "Kichik"), (Size::M, "O'rta")])
            .item(Size::L, "Katta")
            .on_changed(move |_| changes.update(|c| *c += 1))
    });
    let select = dom.by_tag("select")[0];
    let options = dom.by_tag("option");
    let selected = |dom: &MockBackend| {
        options
            .iter()
            .map(|o| dom.prop(*o, "selected").as_deref() == Some("true"))
            .collect::<Vec<_>>()
    };
    assert_eq!(options.len(), 3);
    assert_eq!(selected(&dom), [false, true, false]);
    assert!(dom.html().contains("O'lcham"));

    dom.change(select, "2");
    assert_eq!(size.get_untracked(), Size::L);
    assert_eq!(changes.get_untracked(), 1);

    dom.change(select, "99"); // noto'g'ri indeks — e'tiborsiz
    dom.change(select, "x");
    assert_eq!(
        (size.get_untracked(), changes.get_untracked()),
        (Size::L, 1)
    );

    size.set(Size::S);
    assert_eq!(selected(&dom), [true, false, false]);
}

#[test]
fn slider_clamps_and_shows_value() {
    let dom = MockBackend::install();
    let minutes = signal(30);
    nur::mount("#app", move || {
        Slider::new(minutes)
            .range(0, 120)
            .step(15)
            .label("Davomiyligi")
            .value_text(|m| format!("{m} daqiqa"))
    });
    let input = dom.by_class("nur-slider__input")[0];
    assert_eq!(dom.attr(input, "type").as_deref(), Some("range"));
    assert_eq!(dom.attr(input, "step").as_deref(), Some("15"));
    assert_eq!(dom.prop(input, "value").as_deref(), Some("30"));
    assert_eq!(dom.style_of(input, "--nur-fill").as_deref(), Some("25%"));
    assert_eq!(
        dom.attr(input, "aria-valuetext").as_deref(),
        Some("30 daqiqa")
    );

    dom.input(input, "90");
    assert_eq!(minutes.get_untracked(), 90);
    assert_eq!(dom.text(dom.by_class("nur-slider__value")[0]), "90 daqiqa");
    assert_eq!(dom.style_of(input, "--nur-fill").as_deref(), Some("75%"));

    dom.input(input, "500");
    assert_eq!(minutes.get_untracked(), 120, "chegaradan oshmaydi");
    dom.input(input, "");
    assert_eq!(minutes.get_untracked(), 120);
}

#[test]
fn date_field_and_today() {
    let dom = MockBackend::install();
    dom.set_today("2026-12-07");
    let due = signal(String::new());
    nur::mount("#app", move || TextField::date(due).label("Muddat"));
    let input = dom.by_class("nur-field__input")[0];
    assert_eq!(dom.attr(input, "type").as_deref(), Some("date"));
    dom.input(input, "2026-12-31");
    assert_eq!(due.get_untracked(), "2026-12-31");
    assert_eq!(nur::today(), "2026-12-07");
}

#[test]
fn reorderable_list_drag_and_keyboard() {
    let dom = MockBackend::install();
    let fruits = signal(vec!["olma", "nok", "uzum", "anor"]);
    let key = |f: &&str| match *f {
        "olma" => 1,
        "nok" => 2,
        "uzum" => 3,
        _ => 4,
    };
    let built = signal(0u32);
    nur::mount("#app", move || {
        ReorderableListView::builder(
            move || fruits.get(),
            key,
            move |f| {
                built.update(|b| *b += 1);
                Text::new(f)
            },
        )
        .on_reorder(move |from, to| {
            fruits.update(|v| {
                let item = v.remove(from);
                v.insert(to, item);
            })
        })
    });
    let order = |dom: &MockBackend| -> Vec<String> {
        dom.by_class("nur-reorder__body")
            .into_iter()
            .map(|n| dom.text(n))
            .collect()
    };
    let handle = |dom: &MockBackend, i: usize| dom.by_class("nur-reorder__handle")[i];
    assert_eq!(order(&dom), ["olma", "nok", "uzum", "anor"]);

    // "olma"ni sudrab "uzum" ustiga, so'ng "anor" ustiga olib boramiz.
    let olma = handle(&dom, 0);
    dom.fire(
        olma,
        "pointerdown",
        nur::prelude::Event {
            value: "1".into(),
            key: "handle".into(),
            ..Default::default()
        },
    );
    assert_eq!(dom.by_class("is-dragging").len(), 1);
    assert_eq!(dom.by_class("is-reordering").len(), 1);
    dom.drag(olma, "1", &["3", "4"]);
    assert_eq!(order(&dom), ["nok", "uzum", "anor", "olma"]);
    assert!(
        dom.by_class("is-dragging").is_empty(),
        "qo'yib yuborilgach tugaydi"
    );
    assert_eq!(
        built.get_untracked(),
        4,
        "qatorlar qayta qurilmaydi, ko'chiriladi"
    );

    // Dastaksiz bosish sudrashni boshlamaydi.
    dom.fire(
        dom.by_class("nur-reorder__body")[0],
        "pointerdown",
        nur::prelude::Event {
            value: "2".into(),
            ..Default::default()
        },
    );
    assert!(dom.by_class("is-dragging").is_empty());

    // Klaviatura: "olma" (oxirida) — yuqoriga, so'ng boshiga.
    let olma = handle(&dom, 3);
    dom.key(olma, "ArrowUp");
    assert_eq!(order(&dom), ["nok", "uzum", "olma", "anor"]);
    dom.key(olma, "Home");
    assert_eq!(order(&dom), ["olma", "nok", "uzum", "anor"]);
    assert_eq!(dom.focused(), Some(olma), "fokus dastakda qoladi");
    dom.key(olma, "ArrowUp");
    assert_eq!(order(&dom)[0], "olma", "chegaradan chiqmaydi");
    dom.key(olma, "End");
    assert_eq!(order(&dom), ["nok", "uzum", "anor", "olma"]);
}

#[test]
fn toggles_are_controlled_by_their_value() {
    let dom = MockBackend::install();
    let locked = signal(false);
    let on = signal(false);
    nur::mount("#app", move || {
        Switch::new(move || on.get()).on_changed(move |v| {
            if !locked.get_untracked() {
                on.set(v);
            }
        })
    });
    let switch = dom.by_class("nur-switch")[0];
    dom.toggle(switch);
    assert_eq!(dom.prop(switch, "checked").as_deref(), Some("true"));
    locked.set(true);
    dom.toggle(switch);
    assert_eq!(
        dom.prop(switch, "checked").as_deref(),
        Some("true"),
        "ilova rad etdi — kalit qaytdi"
    );
    on.set(false);
    assert_eq!(dom.prop(switch, "checked").as_deref(), Some("false"));
}

#[test]
fn bar_chart_scales_labels_and_table() {
    let dom = MockBackend::install();
    let data = signal(vec![2u32, 0, 4]);
    nur::mount("#app", move || {
        BarChart::new(move || {
            data.get()
                .into_iter()
                .enumerate()
                .map(|(i, v)| {
                    Bar::new(["Du", "Se", "Ch"][i], v)
                        .detail(["Dushanba", "Seshanba", "Chorshanba"][i])
                        .highlight(i == 0)
                })
                .collect()
        })
        .semantic_label("Haftalik")
        .value_text(|n| format!("{n} ta"))
    });
    let heights = |dom: &MockBackend| -> Vec<String> {
        dom.by_class("nur-chart__bar")
            .into_iter()
            .map(|b| dom.style_of(b, "height").unwrap())
            .collect()
    };
    let values = |dom: &MockBackend| -> Vec<String> {
        dom.by_class("nur-chart__value")
            .into_iter()
            .map(|b| dom.text(b))
            .collect()
    };
    assert_eq!(heights(&dom), ["50%", "0%", "100%"]);
    assert_eq!(
        values(&dom),
        ["2 ta", "4 ta"],
        "faqat bugungi va eng kattasi"
    );
    let cols = dom.by_class("nur-chart__col");
    assert_eq!(
        dom.attr(cols[1], "aria-label").as_deref(),
        Some("Seshanba: 0 ta")
    );
    assert_eq!(dom.attr(cols[0], "tabindex").as_deref(), Some("0"));

    data.set(vec![8, 0, 4]);
    assert_eq!(heights(&dom), ["100%", "0%", "50%"]);
    assert_eq!(values(&dom), ["8 ta"]);

    // Jadval ko'rinishi.
    dom.click(dom.by_text("Jadval").unwrap());
    assert!(dom.by_class("nur-chart__plot").is_empty());
    let rows: Vec<String> = dom.by_tag("tr").into_iter().map(|r| dom.text(r)).collect();
    assert_eq!(rows, ["Dushanba8 ta", "Seshanba0 ta", "Chorshanba4 ta"]);
    dom.click(dom.by_text("Grafik").unwrap());
    assert_eq!(dom.by_class("nur-chart__col").len(), 3);
    data.set(vec![]);
    assert!(dom.by_class("nur-chart__col").is_empty());
}
