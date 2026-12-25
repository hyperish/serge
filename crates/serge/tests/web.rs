//! The contract examples on the web target, in a real browser
//! (`wasm-bindgen-test`, headless Chrome): signals update the DOM, regions
//! and keyed lists follow them, events reach handlers, canvases paint, and
//! the router follows links and the browser history.
#![cfg(target_arch = "wasm32")]
#![allow(missing_docs)]

use hyve::prelude::*;
use serge::prelude::*;
use serge::testing::{hydrate, mount, mount_with_theme};
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web_sys::{Element as DomElement, HtmlElement, HtmlInputElement};

wasm_bindgen_test_configure!(run_in_browser);

fn container() -> DomElement {
    let doc = web_sys::window().unwrap().document().unwrap();
    let el = doc.create_element("div").unwrap();
    doc.body().unwrap().append_child(&el).unwrap();
    el
}

fn texts(root: &DomElement, selector: &str) -> Vec<String> {
    let list = root.query_selector_all(selector).unwrap();
    (0..list.length())
        .filter_map(|i| list.item(i))
        .map(|n| n.text_content().unwrap_or_default())
        .collect()
}

fn find(root: &DomElement, selector: &str, text: &str) -> HtmlElement {
    let list = root.query_selector_all(selector).unwrap();
    (0..list.length())
        .filter_map(|i| list.item(i))
        .find(|n| n.text_content().as_deref() == Some(text))
        .unwrap_or_else(|| panic!("no {selector} shows {text:?}"))
        .unchecked_into()
}

async fn sleep(ms: i32) {
    let p = js_sys::Promise::new(&mut |resolve, _| {
        web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms)
            .unwrap();
    });
    wasm_bindgen_futures::JsFuture::from(p).await.unwrap();
}

#[component]
pub fn CounterCard() -> Element {
    let mut count = signal(0);

    ui! {
        Card { padding: 16px, gap: 12px,
            Text { "Count: {count()}" }
            Button {
                text: "Increment",
                clicked => { count += 1; }
            }
        }
    }
}

#[wasm_bindgen_test]
fn the_counter_counts_in_the_dom() {
    let c = container();
    let m = mount(&c, Scope::root(), || ui! { CounterCard {} });
    assert_eq!(texts(&c, ".serge-text"), ["Count: 0"]);
    let label = c.query_selector(".serge-text").unwrap().unwrap();
    let text_node = label.first_child().unwrap();
    let b = find(&c, ".serge-button", "Increment");
    b.click();
    b.click();
    assert_eq!(texts(&c, ".serge-text"), ["Count: 2"]);
    assert!(text_node.is_same_node(label.first_child().as_ref()));
    // Real elements with the card's style.
    let card: HtmlElement = c
        .query_selector(".serge-card")
        .unwrap()
        .unwrap()
        .unchecked_into();
    // Only the properties `ui!` set are inline; the rest is the class rule.
    assert_eq!(
        card.get_attribute("style").as_deref(),
        Some("padding: 16px; gap: 12px;")
    );
    m.unmount();
    assert_eq!(c.child_element_count(), 0);
}

#[path = "support/parity.rs"]
mod parity;

#[path = "support/layout.rs"]
mod layout;

/// The browser lays out wrapping, absolute and clipping views where taffy
/// does on native targets (`tests/cpu.rs`), and 375px does not scroll
/// sideways.
#[wasm_bindgen_test]
fn wrapped_and_positioned_views_get_the_native_boxes() {
    let c = container();
    let el: &HtmlElement = c.unchecked_ref();
    el.style()
        .set_property("width", &format!("{}px", layout::WIDTH))
        .unwrap();
    let m = mount(&c, Scope::root(), || ui! { layout::Wrapped {} });
    let origin = c.get_bounding_client_rect();
    let views = c.query_selector_all(".serge-view").unwrap();
    let boxes: Vec<Rect> = (0..views.length())
        .map(|i| {
            let view: DomElement = views.item(i).unwrap().unchecked_into();
            let r = view.get_bounding_client_rect();
            Rect::new(
                (r.x() - origin.x()) as f32,
                (r.y() - origin.y()) as f32,
                r.width() as f32,
                r.height() as f32,
            )
        })
        .collect();
    assert_eq!(boxes, layout::BOXES);
    assert!(c.scroll_width() <= c.client_width(), "{}", c.scroll_width());
    m.unmount();
}

#[path = "support/content.rs"]
mod content;

#[path = "support/document.rs"]
mod document;

/// What server rendering writes for `content::Content` (`tests/ssr.rs`).
const CONTENT: &str = include_str!("fixtures/content.html");
const PROSE: &str = include_str!("fixtures/prose.html");

/// A page from Markdown is the server's bytes too: built, cloned from the
/// templates that made, and adopted without rebuilding its elements.
#[wasm_bindgen_test]
fn a_document_matches_server_html_new_cloned_and_hydrated() {
    let marked = PROSE
        .strip_prefix("<!--region-->")
        .and_then(|h| h.strip_suffix("<!--/region-->"));
    let expected = parity::without_server_marks(marked.unwrap_or(PROSE));
    let c = container();
    let twice = signal(false);
    let m = mount(&c, Scope::root(), move || {
        ui! {
            View {
                document::Guide {}
                if twice() { document::Guide {} }
            }
        }
    });
    let bare = |html: String| {
        html.replace("<!--region-->", "")
            .replace("<!--/region-->", "")
    };
    let html = bare(c.first_element_child().unwrap().inner_html());
    assert_eq!(html, bare(expected.clone()));
    let templates = m.stats().templates;
    twice.set(true);
    let html = bare(c.first_element_child().unwrap().inner_html());
    assert_eq!(html, bare(expected.repeat(2)));
    assert_eq!(m.stats().templates, templates, "the clones made templates");
    m.unmount();
    c.remove();

    // Another page where the first was drawn, as a router does.
    let c = container();
    let path = signal("/docs");
    let m = mount(&c, Scope::root(), move || {
        ui! {
            for page in document::PAGES.iter().find(|p| p.path == path()) {
                key: page.path,
                document::Document { page: page }
            }
        }
    });
    let links = || c.query_selector_all(".serge-prose a").unwrap().length();
    assert_eq!(links(), 2);
    path.set("/docs/guide");
    assert_eq!(c.query_selector_all(".serge-prose").unwrap().length(), 1);
    let drawn = c.query_selector(".serge-prose").unwrap().unwrap();
    assert_eq!(drawn.outer_html(), bare(expected.clone()));
    m.unmount();
    c.remove();

    let c = container();
    c.set_inner_html(PROSE);
    let find = |selector: &str| c.query_selector(selector).unwrap().unwrap();
    let before = [
        ".serge-prose",
        ".serge-kw",
        "h3",
        "blockquote li",
        "td code",
        "del",
    ];
    let elements = before.map(find);
    let m = hydrate(&c, Scope::root(), || ui! { document::Guide {} });
    for (selector, element) in before.into_iter().zip(elements) {
        assert!(
            element.is_same_node(Some(find(selector).as_ref())),
            "{selector} was rebuilt"
        );
    }
    assert_eq!(c.inner_html(), parity::without_server_marks(PROSE));
    m.unmount();
    c.remove();
}

/// The content widgets are the server's bytes when the browser builds them:
/// the first time (each place makes its template), and again from the
/// templates, with a heading of another level at the same place.
#[wasm_bindgen_test]
fn content_widgets_match_server_html_new_and_cloned() {
    let expected = parity::without_server_marks(CONTENT);
    let c = container();
    let twice = signal(false);
    let m = mount(&c, Scope::root(), move || {
        ui! {
            View {
                content::Content {}
                if twice() { content::Content {} }
            }
        }
    });
    let html = c.first_element_child().unwrap().inner_html();
    let first = html.strip_suffix("<!--region--><!--/region-->").unwrap();
    assert_eq!(first, expected);
    let templates = m.stats().templates;
    twice.set(true);
    let html = c.first_element_child().unwrap().inner_html();
    let second = html
        .strip_prefix(&format!("{expected}<!--region-->"))
        .and_then(|h| h.strip_suffix("<!--/region-->"))
        .unwrap();
    assert_eq!(second, expected);
    assert_eq!(m.stats().templates, templates, "the clones made templates");
    m.unmount();
    c.remove();
}

/// Hydration keeps the server's content elements, makes the texts between
/// them again so that signals reach them, and leaves a disclosure the way
/// its reader set it.
#[wasm_bindgen_test]
fn hydration_adopts_content_and_keeps_an_opened_disclosure() {
    let c = container();
    c.set_inner_html(CONTENT);
    let find = |selector: &str| c.query_selector(selector).unwrap().unwrap();
    let main = find("main");
    let code = find("p code");
    let image = find("img");
    let details = find("details");
    details.set_attribute("open", "").unwrap();
    let open = c.query_selector_all("details").unwrap().item(1).unwrap();
    let open: DomElement = open.unchecked_into();
    open.remove_attribute("open").unwrap();
    let writes = watch_style_writes(&c);
    let m = hydrate(&c, Scope::root(), || ui! { content::Content {} });
    let n = writes.call0(&wasm_bindgen::JsValue::NULL).unwrap();
    assert_eq!(n.as_f64().unwrap(), 0.0, "hydration wrote style attributes");
    for (selector, before) in [("main", main), ("p code", code), ("img", image)] {
        assert!(
            before.is_same_node(Some(find(selector).as_ref())),
            "{selector} was rebuilt"
        );
    }
    assert!(details.has_attribute("open"), "hydration closed it");
    assert!(!open.has_attribute("open"), "hydration opened it");
    details.remove_attribute("open").unwrap();
    open.set_attribute("open", "").unwrap();
    assert_eq!(c.inner_html(), parity::without_server_marks(CONTENT));
    m.unmount();
    c.remove();
}

/// Texts among inline widgets, and what is fixed or follows a signal.
#[wasm_bindgen_test]
fn mixed_text_and_content_attributes_follow_signals() {
    let c = container();
    let n = signal(1);
    let m = mount(&c, Scope::root(), move || {
        ui! {
            Paragraph { "{n()} of " Strong { "{n() + 1}" } if n() > 1 { Span { "!" } } "\n" }
            Disclosure { summary: "Step {n()}", open: n() > 1, Text { "Body" } }
            Image { src: WebAsset::new(format!("/{}.png", n())).with_size(4, 2), alt: "Step {n()}", priority: n() > 1 }
        }
    });
    let text = |s: &str| {
        c.query_selector(s)
            .unwrap()
            .unwrap()
            .text_content()
            .unwrap()
    };
    let attribute = |s: &str, a: &str| c.query_selector(s).unwrap().unwrap().get_attribute(a);
    assert_eq!(text("p"), "1 of 2\n");
    assert_eq!(attribute("details", "open"), None);
    assert_eq!(attribute("img", "src").as_deref(), Some("/1.png"));
    assert_eq!(attribute("img", "loading").as_deref(), Some("lazy"));
    n.set(2);
    assert_eq!(text("p"), "2 of 3!\n");
    assert_eq!(text("summary"), "Step 2");
    assert_eq!(attribute("details", "open").as_deref(), Some(""));
    assert_eq!(attribute("img", "src").as_deref(), Some("/2.png"));
    assert_eq!(attribute("img", "alt").as_deref(), Some("Step 2"));
    assert_eq!(attribute("img", "fetchpriority").as_deref(), Some("high"));
    m.unmount();
    assert_eq!(c.inner_html(), "");
    c.remove();
}

/// The checks of a development build read a property's value where it is
/// written, not once more.
#[wasm_bindgen_test]
fn a_property_is_evaluated_once() {
    let c = container();
    let runs = std::rc::Rc::new(std::cell::Cell::new(0));
    let r = runs.clone();
    let m = mount(&c, Scope::root(), move || {
        let r = r.clone();
        ui! {
            View { role: Role::Region, label: { r.set(r.get() + 1); String::from("Part") } }
        }
    });
    let part = c.first_element_child().unwrap();
    assert_eq!(part.get_attribute("aria-label").as_deref(), Some("Part"));
    assert_eq!(part.tag_name(), "SECTION");
    assert_eq!(runs.get(), 1);
    m.unmount();
    c.remove();
}

/// What server rendering writes for `parity::Parity` (`tests/ssr.rs`).
const PARITY: &str = include_str!("fixtures/parity.html");

fn computed(el: &DomElement, property: &str) -> String {
    web_sys::window()
        .unwrap()
        .get_computed_style(el)
        .unwrap()
        .unwrap()
        .get_property_value(property)
        .unwrap()
}

/// The browser builds the bytes server rendering wrote, in every theme:
/// the theme only changes the variables the page (here, the container)
/// sets, never the markup.
#[wasm_bindgen_test]
fn the_dom_matches_server_html_in_both_themes() {
    let expected = parity::without_server_marks(PARITY);
    let mut muted = Vec::new();
    for theme in [None, Some(serge::Theme::LIGHT), Some(serge::Theme::DARK)] {
        let c = container();
        let m = match theme {
            None => mount(&c, Scope::root(), || ui! { parity::Parity {} }),
            Some(t) => mount_with_theme(&c, Scope::root(), t, || ui! { parity::Parity {} }),
        };
        assert_eq!(c.inner_html(), expected, "{theme:?}");
        let text = c
            .query_selector_all(".serge-text")
            .unwrap()
            .item(1)
            .unwrap();
        muted.push(computed(text.unchecked_ref(), "color"));
        m.unmount();
        assert_eq!(c.get_attribute("style").unwrap_or_default(), "");
        c.remove();
    }
    // `color: var(--serge-muted)` is each theme's muted color.
    assert_eq!(muted[1], "rgb(99, 106, 120)");
    assert_eq!(muted[2], "rgb(154, 161, 173)");
}

#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
export function watchStyleWrites(root) {
  const o = new MutationObserver(() => {});
  o.observe(root, { subtree: true, attributes: true, attributeFilter: ["style"] });
  return () => { const n = o.takeRecords().filter(r => r.target !== root).length; o.disconnect(); return n; };
}
"#)]
extern "C" {
    #[wasm_bindgen(js_name = watchStyleWrites)]
    fn watch_style_writes(root: &DomElement) -> js_sys::Function;
}

/// Hydration adopts the server's elements and never writes `style` on them
/// (the container's own variables are the adaptive layout's): the server's
/// HTML is already right for the page's theme.
#[wasm_bindgen_test]
fn hydration_keeps_server_html_and_writes_no_style() {
    let c = container();
    c.set_attribute("data-theme", "dark").unwrap();
    c.set_inner_html(PARITY);
    let card = c.first_element_child().unwrap();
    let writes = watch_style_writes(&c);
    let m = hydrate(&c, Scope::root(), || ui! { parity::Parity {} });
    let n = writes
        .call0(&wasm_bindgen::JsValue::NULL)
        .unwrap()
        .as_f64()
        .unwrap();
    assert_eq!(n, 0.0, "hydration wrote style attributes");
    let now = c.first_element_child().unwrap();
    assert!(
        card.is_same_node(Some(now.as_ref())),
        "the card was rebuilt"
    );
    assert_eq!(c.inner_html(), parity::without_server_marks(PARITY));
    let text = c
        .query_selector_all(".serge-text")
        .unwrap()
        .item(1)
        .unwrap();
    assert_eq!(
        computed(text.unchecked_ref(), "color"),
        "rgb(154, 161, 173)"
    );
    m.unmount();
    c.remove();
}

#[derive(Clone, PartialEq, Debug)]
pub struct Todo {
    pub id: u32,
    pub title: String,
    pub done: bool,
}

#[component]
pub fn Todos() -> Element {
    let todos = signal(vec![
        Todo {
            id: 1,
            title: "write spec".into(),
            done: false,
        },
        Todo {
            id: 2,
            title: "ship".into(),
            done: false,
        },
    ]);
    let draft = signal(String::new());
    let next = signal(3u32);
    let show_done = signal(true);
    ui! {
        Stack {
            Input {
                value: draft(),
                placeholder: "New task",
                changed(t) => { draft.set(t); },
                submitted => {
                    let title = draft.get();
                    if !title.is_empty() {
                        todos.update(|v| v.push(Todo { id: next.get(), title, done: false }));
                        next.update(|n| *n += 1);
                        draft.set(String::new());
                    }
                }
            }
            for todo in todos() {
                key: todo.id,
                if show_done() || !todo.done {
                    Checkbox {
                        text: todo.title.clone(),
                        checked: todo.done,
                        changed(c) => {
                            let id = todo.id;
                            todos.update(|v| if let Some(t) = v.iter_mut().find(|t| t.id == id) { t.done = c; });
                        }
                    }
                }
            }
            Button {
                text: if show_done() { "Hide done" } else { "Show done" },
                clicked => { show_done.set(!show_done.get()); }
            }
            Button { text: "Reverse", clicked => { todos.update(|v| v.reverse()); } }
            Text { "{todos.with(|v| v.iter().filter(|t| !t.done).count())} left" }
        }
    }
}

fn type_and_enter(input: &HtmlInputElement, text: &str) {
    input.set_value(text);
    input
        .dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();
    let init = web_sys::KeyboardEventInit::new();
    init.set_key("Enter");
    let e = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
    input.dispatch_event(&e).unwrap();
}

#[wasm_bindgen_test]
fn regions_keyed_lists_and_inputs_follow_signals() {
    let c = container();
    let _m = mount(&c, Scope::root(), || ui! { Todos {} });
    let labels = || texts(&c, ".serge-checkbox span");
    assert_eq!(labels(), ["write spec", "ship"]);
    let input: HtmlInputElement = c
        .query_selector(".serge-input")
        .unwrap()
        .unwrap()
        .unchecked_into();
    assert_eq!(input.placeholder(), "New task");
    type_and_enter(&input, "test it");
    assert_eq!(labels(), ["write spec", "ship", "test it"]);
    assert_eq!(input.value(), "", "the draft was cleared");
    assert_eq!(texts(&c, ".serge-text"), ["3 left"]);

    // Toggling a checkbox (a real click) updates the count.
    let ship: HtmlElement = find(&c, ".serge-checkbox", "ship");
    let check: HtmlElement = ship
        .query_selector("input")
        .unwrap()
        .unwrap()
        .unchecked_into();
    check.click();
    assert_eq!(texts(&c, ".serge-text"), ["2 left"]);

    // Keyed items whose value is unchanged move instead of being rebuilt
    // (a changed value under the same key, like the toggle above, rebuilds
    // that item).
    let ship_node = find(&c, ".serge-checkbox", "ship");
    find(&c, ".serge-button", "Reverse").click();
    assert_eq!(labels(), ["test it", "ship", "write spec"]);
    let ship_again = find(&c, ".serge-checkbox", "ship");
    assert!(
        ship_again.is_same_node(Some(&ship_node)),
        "the same DOM node was moved"
    );

    find(&c, ".serge-button", "Hide done").click();
    assert_eq!(labels(), ["test it", "write spec"]);
    find(&c, ".serge-button", "Show done").click();
    assert_eq!(labels(), ["test it", "ship", "write spec"]);
}

#[component]
pub fn Exposure() -> Element {
    let exposure = signal(0.0_f32);
    ui! {
        Card {
            Text { "Exposure: {exposure():.2}" }
            Slider { range: -5.0..=5.0, value: exposure(), changed(v) => { exposure.set(v); } }
            Canvas {
                height: 64px,
                paint(bounds, ctx) => {
                    let w = bounds.width * (exposure() + 5.0) / 10.0;
                    ctx.fill_rect(Rect::new(0.0, 0.0, w, bounds.height), Color::hex(0x3b5bdb));
                }
            }
        }
    }
}

fn pixel(canvas: &web_sys::HtmlCanvasElement, x: f64, y: f64) -> [u8; 4] {
    let ctx: web_sys::CanvasRenderingContext2d =
        canvas.get_context("2d").unwrap().unwrap().unchecked_into();
    let d = ctx.get_image_data(x, y, 1.0, 1.0).unwrap().data();
    [d[0], d[1], d[2], d[3]]
}

#[wasm_bindgen_test]
async fn sliders_drive_text_and_canvas_paint() {
    let c = container();
    let _m = mount(&c, Scope::root(), || ui! { Exposure {} });
    assert_eq!(texts(&c, ".serge-text"), ["Exposure: 0.00"]);
    let canvas: web_sys::HtmlCanvasElement = c
        .query_selector("canvas")
        .unwrap()
        .unwrap()
        .unchecked_into();
    // Wait for the first ResizeObserver paint, including on a software GPU.
    for _ in 0..60 {
        let (w, h) = (f64::from(canvas.width()), f64::from(canvas.height()));
        if w > 0.0 && h > 0.0 && pixel(&canvas, w * 0.25, h * 0.5) == [0x3b, 0x5b, 0xdb, 255] {
            break;
        }
        sleep(16).await;
    }
    assert!(canvas.width() > 0, "sized");
    let w = f64::from(canvas.width());
    let y = f64::from(canvas.height()) / 2.0;
    assert_eq!(pixel(&canvas, w * 0.25, y), [0x3b, 0x5b, 0xdb, 255]);
    assert_eq!(pixel(&canvas, w * 0.75, y)[3], 0, "right half empty");

    let slider: HtmlInputElement = c
        .query_selector(".serge-slider")
        .unwrap()
        .unwrap()
        .unchecked_into();
    slider.set_value("5");
    slider
        .dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();
    assert_eq!(texts(&c, ".serge-text"), ["Exposure: 5.00"]);
    assert_eq!(
        pixel(&canvas, w * 0.75, y),
        [0x3b, 0x5b, 0xdb, 255],
        "repainted"
    );
}

#[component]
pub fn Home() -> Element {
    ui! {
        Stack {
            Text { "Home" }
            Link { to: "/projects/7?tab=files", "Open project 7" }
        }
    }
}

#[component]
pub fn ProjectScreen(id: Path<u32>) -> Element {
    let id = *id;
    ui! {
        Stack {
            Text { "Project {id}" }
            Button { text: "Back", clicked => { back(); } }
        }
    }
}

#[wasm_bindgen_test]
async fn links_and_history_drive_the_router() {
    let start = web_sys::window().unwrap().location().pathname().unwrap();
    let app = SergeApp::new()
        .feature(
            feature()
                .route("/", Home)
                .route("/projects/{id}", ProjectScreen),
        )
        .start_path("/")
        .assemble()
        .unwrap();
    let c = container();
    let _m = mount(&c, app.scope.clone(), move || app.element());
    assert_eq!(texts(&c, ".serge-text"), ["Home"]);
    find(&c, ".serge-link", "Open project 7").click();
    assert_eq!(texts(&c, ".serge-text"), ["Project 7"]);
    find(&c, ".serge-button", "Back").click();
    assert_eq!(texts(&c, ".serge-text"), ["Home"]);
    // The test page's own address is untouched (the memory history is used
    // without `serge_web_dom::run`).
    assert_eq!(
        web_sys::window().unwrap().location().pathname().unwrap(),
        start
    );
}

#[component]
pub fn Activation() -> Element {
    ui! {
        Stack {
            Text { "Links" }
            Link { to: "/projects/8", "Routed" }
            Link { to: "projects/9", "Relative" }
            Link { to: "https://example.com/x", "Other origin" }
            Link { to: "mailto:a@example.com", "Mail" }
            Link { to: "#section", "Anchor" }
            Link { to: "/projects/7#files", "Path with fragment" }
            Link { to: "/not-drawn", "Not drawn" }
            Link { to: "/projects/10", "Targeted" }
            Link { to: "/projects/11", "Downloaded" }
        }
    }
}

/// Records whether the app prevented each click that bubbles to `root`,
/// then prevents it, so a click the app leaves to the browser does not
/// navigate the test page away.
fn record_clicks(root: &DomElement) -> std::rc::Rc<std::cell::RefCell<Vec<bool>>> {
    use wasm_bindgen::closure::Closure;
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = seen.clone();
    let f = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        log.borrow_mut().push(e.default_prevented());
        e.prevent_default();
    });
    root.add_event_listener_with_callback("click", f.as_ref().unchecked_ref())
        .unwrap();
    f.forget();
    seen
}

fn click_with(el: &HtmlElement, init: &web_sys::MouseEventInit) {
    init.set_bubbles(true);
    init.set_cancelable(true);
    let e = web_sys::MouseEvent::new_with_mouse_event_init_dict("click", init).unwrap();
    el.dispatch_event(&e).unwrap();
}

/// Link activation (`docs/03-adapters-and-pipeline.md` §1.1): only a plain
/// primary click on a same-origin address the client router draws goes to
/// the router; the browser keeps every other click.
#[wasm_bindgen_test]
fn only_plain_clicks_on_drawn_same_origin_paths_go_to_the_router() {
    let app = SergeApp::new()
        .feature(
            feature()
                .route("/", Activation)
                .route("/projects/{id}", ProjectScreen),
        )
        .start_path("/")
        .assemble()
        .unwrap();
    let c = container();
    let prevented = record_clicks(&c);
    let _m = mount(&c, app.scope.clone(), move || app.element());
    let link = |text| find(&c, ".serge-link", text);
    let last = || {
        *prevented
            .borrow()
            .last()
            .expect("a click reached the container")
    };

    // Left to the browser: not prevented, the screen stays.
    for text in [
        "Other origin",
        "Mail",
        "Anchor",
        "Path with fragment",
        "Not drawn",
    ] {
        link(text).click();
        assert!(!last(), "{text} was routed");
        assert_eq!(texts(&c, ".serge-text"), ["Links"], "{text}");
    }
    link("Targeted").set_attribute("target", "_blank").unwrap();
    link("Targeted").click();
    assert!(!last(), "a link with a target was routed");
    link("Downloaded").set_attribute("download", "").unwrap();
    link("Downloaded").click();
    assert!(!last(), "a link with download was routed");
    for (name, init) in [
        ("alt", {
            let i = web_sys::MouseEventInit::new();
            i.set_alt_key(true);
            i
        }),
        ("ctrl", {
            let i = web_sys::MouseEventInit::new();
            i.set_ctrl_key(true);
            i
        }),
        ("meta", {
            let i = web_sys::MouseEventInit::new();
            i.set_meta_key(true);
            i
        }),
        ("shift", {
            let i = web_sys::MouseEventInit::new();
            i.set_shift_key(true);
            i
        }),
        ("middle button", {
            let i = web_sys::MouseEventInit::new();
            i.set_button(1);
            i
        }),
    ] {
        click_with(&link("Routed"), &init);
        assert!(!last(), "a {name} click was routed");
        assert_eq!(texts(&c, ".serge-text"), ["Links"], "{name}");
    }

    // Routed: prevented, and the router draws the screen. A relative `to`
    // resolves against the page's address, as the browser would.
    click_with(&link("Routed"), &web_sys::MouseEventInit::new());
    assert!(last(), "a plain click on a drawn path was not routed");
    assert_eq!(texts(&c, ".serge-text"), ["Project 8"]);
    find(&c, ".serge-button", "Back").click();
    assert_eq!(texts(&c, ".serge-text"), ["Links"]);
    // The test runner serves its page at `/`, so `projects/9` is
    // `/projects/9` there.
    let page = web_sys::window().unwrap().location().pathname().unwrap();
    assert_eq!(page, "/");
    link("Relative").click();
    assert!(last(), "a relative path was not routed");
    assert_eq!(texts(&c, ".serge-text"), ["Project 9"]);
}

#[component]
pub fn Missing() -> Element {
    ui! {
        Stack {
            Text { "Nothing here" }
            Link { to: "/", Em { "Start" } " again" }
        }
    }
}

/// The client router draws the app's not-found screen for an address no
/// route matches (`docs/03-adapters-and-pipeline.md` §3.5), so a server's
/// 404 page keeps its content after the app mounts; links out of it are
/// routed as usual.
#[wasm_bindgen_test]
fn unknown_addresses_draw_the_not_found_screen() {
    let app = SergeApp::new()
        .feature(feature().route("/", Home))
        .not_found(Missing)
        .start_path("/nope/at/all")
        .assemble()
        .unwrap();
    let c = container();
    let prevented = record_clicks(&c);
    let _m = mount(&c, app.scope.clone(), move || app.element());
    assert_eq!(texts(&c, ".serge-text"), ["Nothing here"]);
    // The click lands on a widget inside the link.
    find(&c, ".serge-link em", "Start").click();
    assert_eq!(prevented.borrow().as_slice(), [true]);
    assert_eq!(texts(&c, ".serge-text"), ["Home"]);
}

#[component]
pub fn Listed() -> Element {
    ui! {
        Stack {
            Text { "Listed" }
            Link { to: "/projects/1", "Listed project" }
            Link { to: "/projects/2", "Unlisted project" }
        }
    }
}

/// A parameterised `hydrate` route draws only the paths the builder listed
/// in the page (`#serge-listed`, `docs/03-adapters-and-pipeline.md` §3.2):
/// another path of the pattern is not a page of the site, so the router
/// leaves its link to the browser and draws the not-found screen there.
#[wasm_bindgen_test]
fn only_the_listed_paths_of_a_hydrated_pattern_are_drawn() {
    let doc = web_sys::window().unwrap().document().unwrap();
    let block = doc.create_element("script").unwrap();
    block.set_attribute("type", "application/json").unwrap();
    block.set_id("serge-listed");
    block.set_text_content(Some(r#"{"/projects/{id}":["/projects/1"]}"#));
    doc.body().unwrap().append_child(&block).unwrap();
    let app = SergeApp::new()
        .feature(
            feature()
                .route("/", Listed)
                .hydrate_route("/projects/{id}", ProjectScreen)
                // The wasm build drops the listing; the block carries it.
                .paths(|| ["/projects/1"]),
        )
        .not_found(Missing)
        .start_path("/")
        .assemble()
        .unwrap();
    let router = app.router();
    assert!(router.draws("/projects/2"), "before the block is read");
    serge_web_dom::apply_listed_paths(&doc, &app);
    block.remove();
    assert!(router.draws("/projects/1"));
    assert!(!router.draws("/projects/2"));

    let c = container();
    let prevented = record_clicks(&c);
    let _m = mount(&c, app.scope.clone(), move || app.element());
    find(&c, ".serge-link", "Unlisted project").click();
    find(&c, ".serge-link", "Listed project").click();
    assert_eq!(prevented.borrow().as_slice(), [false, true]);
    assert_eq!(texts(&c, ".serge-text"), ["Project 1"]);
    router.navigate("/projects/2");
    assert_eq!(texts(&c, ".serge-text"), ["Nothing here"]);
}

#[component]
pub fn TitledHome() -> Element {
    ui! {
        Stack {
            // A `Head` anywhere in the tree counts, here inside a card.
            Card { Head { title: "Home page", description: "The start" } }
            Text { "Home" }
            Link { to: "/plain", "Plain" }
            Link { to: "/live", "Live" }
        }
    }
}

#[component]
pub fn Plain() -> Element {
    ui! { Stack { Text { "Plain" } Link { to: "/live", "Live" } } }
}

#[component]
pub fn LiveTitle() -> Element {
    let n = signal(1);
    ui! {
        Stack {
            Head { title: format!("Count {}", n()) }
            Button { text: "More", clicked => { n.set(n.get() + 1); } }
        }
    }
}

/// `document.title` follows the page's `Head` (`docs/03-adapters-and-pipeline.md`
/// §3.4): the screen's title over the layout's, the layout's when the
/// screen sets none, a title that reads a signal as it changes, and the
/// app's title once nothing sets one.
#[wasm_bindgen_test]
fn the_document_title_follows_the_mounted_heads() {
    let doc = web_sys::window().unwrap().document().unwrap();
    let before = doc.title();
    let title = serge_web_dom::follow_head_title("Site");
    let app = SergeApp::new()
        .layout(|screen| ui! { View { Head { title: "Site default" } {screen} } })
        .feature(
            feature()
                .route("/", TitledHome)
                .route("/plain", Plain)
                .route("/live", LiveTitle),
        )
        .start_path("/")
        .assemble()
        .unwrap();
    let c = container();
    let mounted = mount(&c, app.scope.clone(), move || app.element());
    title.apply();
    assert_eq!(doc.title(), "Home page");
    find(&c, ".serge-link", "Plain").click();
    assert_eq!(doc.title(), "Site default");
    find(&c, ".serge-link", "Live").click();
    assert_eq!(doc.title(), "Count 1");
    find(&c, ".serge-button", "More").click();
    assert_eq!(doc.title(), "Count 2");
    mounted.unmount();
    assert_eq!(doc.title(), "Site");
    serge_core::set_head_sink(None);
    doc.set_title(&before);
}

#[component]
pub fn LinkTargets() -> Element {
    let to = signal(String::from("notes/1"));
    ui! {
        Stack {
            Link { to: "javascript:alert(1)", "Baked" }
            Link { to: to(), "Live" }
            Button { text: "Script", clicked => { to.set("java\tscript:alert(1)".into()); } }
            Button { text: "Mail", clicked => { to.set(" mailto:a@example.com".into()); } }
        }
    }
}

/// The DOM decides `href` with the function server rendering uses
/// (`serge-web-ssr` checks its output against it), so an adopted element
/// keeps the server's value.
#[wasm_bindgen_test]
fn links_get_the_href_server_rendering_gives_them() {
    let c = container();
    let _m = mount(&c, Scope::root(), || ui! { LinkTargets {} });
    let href = |text| find(&c, ".serge-link", text).get_attribute("href");
    assert_eq!(href("Baked"), None);
    assert_eq!(href("Baked"), serge_core::link_href("javascript:alert(1)"));
    assert_eq!(href("Live").as_deref(), Some("notes/1"));
    find(&c, ".serge-button", "Script").click();
    assert_eq!(href("Live"), None, "a rejected target removes the old href");
    find(&c, ".serge-button", "Mail").click();
    assert_eq!(href("Live").as_deref(), Some("mailto:a@example.com"));
    assert_eq!(href("Live"), serge_core::link_href(" mailto:a@example.com"));
}

#[model]
#[derive(Debug, Clone, PartialEq)]
pub struct Wait {
    pub millis: u32,
}

/// In this (client) build only the call stub remains.
#[server(POST "/slow")]
pub async fn slow_call(input: Wait) -> HyveResult<String> {
    Ok(format!("{}", input.millis))
}

#[component]
pub fn SlowButton() -> Element {
    let status = signal(String::from("idle"));
    ui! {
        Stack {
            Text { "{status()}" }
            Button {
                text: "Call",
                clicked => async move {
                    status.set("calling".into());
                    let r = slow_call(Wait { millis: 5000 }).await;
                    status.set(format!("{r:?}"));
                }
            }
        }
    }
}

#[wasm_bindgen_test]
async fn unmounting_a_view_aborts_its_fetch() {
    // A fetch that never answers and records its abort signal.
    js_sys::eval(
        "window.__serge_fetch = window.fetch; window.__aborted = false; window.__url = null;
         window.fetch = (req) => new Promise((_, reject) => {
           window.__url = req.url;
           req.signal.addEventListener('abort', () => { window.__aborted = true; reject(new DOMException('aborted', 'AbortError')); });
         });",
    )
    .unwrap();
    let scope = Scope::root();
    hyve::api::provide_transport(&scope, serge::RemoteTransport::new("/v1").into_arc());
    let c = container();
    let m = mount(&c, scope, || ui! { SlowButton {} });
    find(&c, ".serge-button", "Call").click();
    sleep(20).await;
    assert_eq!(texts(&c, ".serge-text"), ["calling"]);
    let url = js_sys::eval("window.__url").unwrap().as_string().unwrap();
    assert!(url.ends_with("/v1/slow"), "{url}");
    assert_eq!(
        js_sys::eval("window.__aborted").unwrap().as_bool(),
        Some(false)
    );
    m.unmount();
    sleep(20).await;
    let aborted = js_sys::eval("window.__aborted").unwrap().as_bool();
    js_sys::eval("window.fetch = window.__serge_fetch;").unwrap();
    assert_eq!(
        aborted,
        Some(true),
        "unmounting aborted the in-flight fetch"
    );
}

#[derive(Clone, PartialEq)]
struct Row {
    id: u32,
    name: String,
    done: bool,
}

/// List items are clones of one template per place: creating a hundred rows
/// creates no element per row, and every clone still gets its own text,
/// per-row values written as variables, live input state and handlers.
#[wasm_bindgen_test]
fn list_items_are_cloned_from_templates() {
    let root = container();
    let rows = signal(
        (0..100)
            .map(|id| Row {
                id,
                name: format!("row {id}"),
                done: id % 2 == 0,
            })
            .collect::<Vec<_>>(),
    );
    let clicked = signal(None::<u32>);
    let m = mount(&root, Scope::root(), move || {
        ui! {
            Stack { gap: 4px,
                for row in rows() { key: row.id,
                    Card { padding: 8px, gap: 4px,
                        Text { "{row.name}" }
                        Checkbox { text: "Done", checked: row.done }
                        Input { value: "draft", placeholder: "Note" }
                        Button { text: "Pick", clicked => { clicked.set(Some(row.id)); } }
                    }
                }
            }
        }
    });
    let s = m.stats();
    // The Stack, then the row template: Card, Text, Checkbox, Input, Button.
    assert_eq!(s.templates, 2, "{s:?}");
    assert_eq!(s.created, 6, "{s:?}");
    assert_eq!(s.cloned, 101, "{s:?}");
    let names = texts(&root, ".serge-text");
    assert_eq!(names.len(), 100);
    assert_eq!(names[7], "row 7");
    let boxes = root.query_selector_all(".serge-checkbox input").unwrap();
    let checked = |i: u32| -> bool {
        boxes
            .item(i)
            .unwrap()
            .unchecked_into::<HtmlInputElement>()
            .checked()
    };
    assert!(checked(0) && !checked(1) && checked(2));
    assert_eq!(texts(&root, ".serge-checkbox span")[3], "Done");
    let inputs = root.query_selector_all(".serge-input").unwrap();
    let input: HtmlInputElement = inputs.item(42).unwrap().unchecked_into();
    assert_eq!(input.value(), "draft");
    assert_eq!(input.placeholder(), "Note");
    // Literal styles are in the template.
    let card: HtmlElement = root
        .query_selector(".serge-card")
        .unwrap()
        .unwrap()
        .unchecked_into();
    assert!(
        card.get_attribute("style").unwrap().contains("padding"),
        "{:?}",
        card.get_attribute("style")
    );
    // Handlers are per clone.
    let buttons = root.query_selector_all(".serge-button").unwrap();
    buttons
        .item(13)
        .unwrap()
        .unchecked_into::<HtmlElement>()
        .click();
    assert_eq!(clicked.get(), Some(13));
    // New rows are clones too.
    rows.update(|r| {
        r.push(Row {
            id: 100,
            name: "row 100".into(),
            done: false,
        })
    });
    let s = m.stats();
    assert_eq!((s.created, s.cloned), (6, 102), "{s:?}");
    assert_eq!(texts(&root, ".serge-text").last().unwrap(), "row 100");
    m.unmount();
}

trait Tone {
    const COLOR: StyleColor;
}
struct Calm;
impl Tone for Calm {
    const COLOR: StyleColor = StyleColor::Theme(ThemeColor::Muted, 100);
}
struct Loud;
impl Tone for Loud {
    const COLOR: StyleColor = StyleColor::Theme(ThemeColor::Danger, 100);
}

fn toned<T: Tone>(label: &'static str) -> Element {
    ui! { Text { color: T::COLOR, "{label}" } }
}

/// A generic parameter's `T::X` is a path `ui!` bakes, but it differs
/// between instantiations of one place: each clone still gets its own.
#[wasm_bindgen_test]
fn generic_paths_differ_between_clones_of_one_template() {
    let root = container();
    let m = mount(&root, Scope::root(), || {
        ui! {
            Stack {
                {toned::<Calm>("calm")}
                {toned::<Loud>("loud")}
                {toned::<Calm>("calm again")}
            }
        }
    });
    let styles: Vec<_> = (0..3)
        .map(|i| {
            root.query_selector_all(".serge-text")
                .unwrap()
                .item(i)
                .unwrap()
                .unchecked_into::<DomElement>()
                .get_attribute("style")
                .unwrap()
        })
        .collect();
    assert_eq!(
        styles,
        [
            "color: var(--serge-muted);",
            "color: var(--serge-danger);",
            "color: var(--serge-muted);"
        ]
    );
    let s = m.stats();
    assert_eq!((s.templates, s.cloned), (2, 4), "{s:?}");
    m.unmount();
    root.remove();
}

/// Values written as variables differ between widgets built at the same
/// place, so they are applied to each clone, not baked into the template.
#[wasm_bindgen_test]
fn per_instance_values_are_not_baked() {
    let root = container();
    let _m = mount(&root, Scope::root(), move || {
        let item = |label: &'static str, pad: serge::Length| ui! { Card { padding: pad, Text { "{label}" } } };
        ui! {
            Stack {
                {item("small", serge::px(2.0))}
                {item("large", serge::px(30.0))}
            }
        }
    });
    let cards = root.query_selector_all(".serge-card").unwrap();
    let style = |i| {
        cards
            .item(i)
            .unwrap()
            .unchecked_into::<DomElement>()
            .get_attribute("style")
            .unwrap()
    };
    assert!(style(0).contains("padding: 2px"), "{}", style(0));
    assert!(style(1).contains("padding: 30px"), "{}", style(1));
    assert_eq!(texts(&root, ".serge-text"), ["small", "large"]);
}

#[cfg(feature = "ionic")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
export function adaptiveFixture() {
    const frame = document.createElement('iframe');
    frame.style.cssText = 'width:960px;height:480px;border:0';
    document.body.append(frame);
    const root = frame.contentDocument.createElement('div');
    frame.contentDocument.body.append(root);
    return root;
}
export function layoutOf(root) {
    const win = root.ownerDocument.defaultView;
    return win.getComputedStyle(root.querySelector('.serge-ionic-shell')).gridTemplateAreas;
}
export function resizeRoot(root) { root.ownerDocument.defaultView.frameElement.style.width='390px'; }
export function keyIn(root, key, shift) {
    const win = root.ownerDocument.defaultView;
    root.ownerDocument.activeElement.dispatchEvent(new win.KeyboardEvent('keydown',{key,shiftKey:shift,bubbles:true,cancelable:true}));
}
export function swipe(root) {
    const win=root.ownerDocument.defaultView, el=root.querySelector('.serge-ionic-grip');
    for (const [name,y] of [['pointerdown',12],['pointerup',100]]) {
        el.dispatchEvent(new win.PointerEvent(name,{isPrimary:true,pointerId:4,clientX:80,clientY:y,bubbles:true}));
    }
}
export function removeFrame(root) { root.ownerDocument.defaultView.frameElement.remove(); }
"#)]
extern "C" {
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=adaptiveFixture)]
    fn adaptive_fixture() -> DomElement;
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=layoutOf)]
    fn layout_of(root: &DomElement) -> String;
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=resizeRoot)]
    fn resize_root(root: &DomElement);
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=keyIn)]
    fn key_in(root: &DomElement, key: &str, shift: bool);
    fn swipe(root: &DomElement);
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=removeFrame)]
    fn remove_frame(root: &DomElement);
}

#[cfg(feature = "ionic")]
#[wasm_bindgen_test(async)]
async fn adaptive_navigation_and_sheet_preserve_dom_focus_and_actions() {
    let root = adaptive_fixture();
    let mounted = mount(&root, Scope::root(), || {
        let open = signal(false);
        serge::ionic::shell(
            ui! {Text{"Notes"}},
            ui! {View{
                Button{text:"Edit", clicked=>{open.set(true);}}
                if open.get() { {serge::ionic::sheet("Edit note","Close",ui!{ Input{ placeholder:"Title" } },move ||open.set(false))} }
            }},
        )
    });
    assert_eq!(layout_of(&root), r#""nav main""#);
    let nav = root.query_selector("[role=navigation]").unwrap().unwrap();
    resize_root(&root);
    sleep(30).await;
    assert_eq!(layout_of(&root), r#""main" "nav""#);
    assert!(nav.is_same_node(Some(
        &root.query_selector("[role=navigation]").unwrap().unwrap()
    )));
    let trigger: HtmlElement = root
        .query_selector("button")
        .unwrap()
        .unwrap()
        .unchecked_into();
    trigger.focus().unwrap();
    trigger.click();
    sleep(20).await;
    let doc = root.owner_document().unwrap();
    assert_eq!(doc.active_element().unwrap().tag_name(), "INPUT");
    key_in(&root, "Tab", true);
    assert_eq!(
        doc.active_element().unwrap().text_content().unwrap(),
        "Close"
    );
    key_in(&root, "Tab", false);
    assert_eq!(doc.active_element().unwrap().tag_name(), "INPUT");
    key_in(&root, "Escape", false);
    sleep(20).await;
    assert!(root.query_selector("[role=dialog]").unwrap().is_none());
    assert!(trigger.is_same_node(doc.active_element().as_deref()));
    trigger.click();
    sleep(20).await;
    swipe(&root);
    sleep(20).await;
    assert!(root.query_selector("[role=dialog]").unwrap().is_none());
    mounted.unmount();
    assert_eq!(root.get_attribute("style").unwrap_or_default(), "");
    remove_frame(&root);
}

#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
export async function testViewportDevice() {
  const adapter=await navigator.gpu?.requestAdapter();
  return adapter ? await adapter.requestDevice() : null;
}
export function testViewportDraw() {
  let resolvePixel, rejectPixel;
  const pixel = new Promise((resolve, reject) => { resolvePixel = resolve; rejectPixel = reject; });
  const draw = (device, texture)=>{
    const encoder=device.createCommandEncoder();
    const pass=encoder.beginRenderPass({colorAttachments:[{view:texture.createView(),clearValue:{r:1,g:0,b:0,a:1},loadOp:"clear",storeOp:"store"}]});
    pass.end();
    const buffer=device.createBuffer({size:256,usage:GPUBufferUsage.COPY_DST|GPUBufferUsage.MAP_READ});
    encoder.copyTextureToBuffer({texture},{buffer,bytesPerRow:256},[1,1]);
    device.queue.submit([encoder.finish()]);
    buffer.mapAsync(GPUMapMode.READ).then(()=>{
      const p=new Uint8Array(buffer.getMappedRange());
      resolvePixel(texture.format.startsWith("bgra")?p[2]:p[0]);
      buffer.unmap();buffer.destroy();
    }, rejectPixel);
  };
  draw.pixel = pixel;
  return draw;
}
export async function testViewportPixel(draw) {
  let timer;
  const deadline = new Promise((_, reject) => {
    timer = setTimeout(() => reject(new Error("timed out waiting for WebGPU pixel readback")), 10000);
  });
  try { return await Promise.race([draw.pixel, deadline]); }
  finally { clearTimeout(timer); }
}
export function testViewportDestroy(device){device.destroy();}
"#)]
extern "C" {
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=testViewportDevice)]
    fn viewport_device() -> js_sys::Promise;
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=testViewportDraw)]
    fn viewport_draw() -> js_sys::Function;
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=testViewportPixel)]
    fn viewport_pixel(draw: &js_sys::Function) -> js_sys::Promise;
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=testViewportDestroy)]
    fn viewport_destroy(device: &wasm_bindgen::JsValue);
}

#[wasm_bindgen_test]
async fn external_viewport_webgpu_and_cpu_fallback_follow_resize_and_unmount() {
    use serge::viewport::{StyleProp, Viewport, WebViewport};
    let root = container();
    let device = wasm_bindgen_futures::JsFuture::from(viewport_device())
        .await
        .unwrap();
    let mut producer =
        Viewport::new("3D preview").cpu(|size| Some([0, 100, 0, 255].repeat(size.byte_len()? / 4)));
    let gpu = !device.is_null();
    let draw = viewport_draw();
    if gpu {
        producer = producer.backend(WebViewport::webgpu(&device, &draw));
    } else if option_env!("SERGE_REQUIRE_WEBGPU") == Some("1") {
        panic!("WebGPU device required");
    }
    let m = mount(&root, Scope::root(), move || {
        producer.element([StyleProp::Width(px(80.)), StyleProp::Height(px(40.))])
    });
    let host = root
        .query_selector("[role=img]")
        .unwrap()
        .unwrap()
        .dyn_into::<HtmlElement>()
        .unwrap();
    let fallback = host
        .query_selector("canvas")
        .unwrap()
        .unwrap()
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .unwrap();
    if gpu {
        let pixel = wasm_bindgen_futures::JsFuture::from(viewport_pixel(&draw))
            .await
            .expect("read back the first rendered WebGPU pixel");
        assert_eq!(pixel.as_f64(), Some(255.0));
        viewport_destroy(&device);
    }
    for _ in 0..60 {
        sleep(16).await;
        if fallback.style().get_property_value("display").unwrap() == "block" {
            break;
        }
    }
    assert_eq!(pixel(&fallback, 1., 1.), [0, 100, 0, 255]);
    host.style().set_property("width", "110px").unwrap();
    sleep(70).await;
    assert_eq!(
        fallback.width(),
        (110. * web_sys::window().unwrap().device_pixel_ratio()).round() as u32
    );
    assert_eq!(
        host.get_attribute("aria-label").as_deref(),
        Some("3D preview")
    );
    m.unmount();
    assert!(!fallback.is_connected());
    root.remove();
}
