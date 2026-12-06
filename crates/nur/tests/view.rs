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
        el("ul").child(each(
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
        show(move || on.get(), || span("HA"), || span("YO'Q"))
    });
    assert_eq!(dom.html(), "<nur-r><span>YO'Q</span></nur-r>");
    let live = dom.live_nodes();
    for _ in 0..10 {
        on.update(|v| *v = !*v);
    }
    assert_eq!(dom.html(), "<nur-r><span>YO'Q</span></nur-r>");
    assert_eq!(dom.live_nodes(), live);
}

#[test]
fn reactive_text_attrs_and_classes() {
    let dom = MockBackend::install();
    let n = signal(1);
    nur::mount("#app", move || {
        el("div")
            .class("box")
            .class_if("big", move || n.get() > 5)
            .attr("data-n", move || n.get())
            .child(text(move || format!("n = {}", n.get())))
    });
    assert_eq!(dom.html(), "<div class=\"box\" data-n=\"1\">n = 1</div>");
    n.set(10);
    assert_eq!(
        dom.html(),
        "<div class=\"box big\" data-n=\"10\">n = 10</div>"
    );
}

#[test]
fn text_input_two_way_binding() {
    let dom = MockBackend::install();
    let value = signal(String::from("salom"));
    nur::mount("#app", move || text_input(value));
    let input = dom.by_tag("input")[0];
    assert_eq!(dom.prop(input, "value").as_deref(), Some("salom"));
    dom.input(input, "dunyo");
    assert_eq!(value.get_untracked(), "dunyo");
    value.set("x".into());
    assert_eq!(dom.prop(input, "value").as_deref(), Some("x"));
}

#[test]
fn html_is_escaped() {
    let dom = MockBackend::install();
    nur::mount("#app", || el("p").attr("title", "\"<>").child("<script>&"));
    assert_eq!(
        dom.html(),
        "<p title=\"&quot;&lt;&gt;\">&lt;script&gt;&amp;</p>"
    );
}

#[test]
fn missing_root_is_reported_not_panicking() {
    let dom = MockBackend::install();
    assert!(nur::mount("#yoq", || span("x")).is_none());
    assert!(dom.logs()[0].1.contains("topilmadi"));
}
