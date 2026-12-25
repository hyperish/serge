//! `serge-web-dom` — the web target: mounts `Element`s as real DOM and keeps
//! it in sync with signals at the finest grain the tree describes (one
//! effect per dynamic property; `if` regions and keyed `for` lists between
//! comment markers). Canvases draw their `PaintCtx` commands with the 2D
//! context; the router uses the browser history.
//!
//! Widgets written in `ui!` are cloned from a template per place in the
//! source (`Site`): the first widget built there creates the template — its
//! element with every source literal (`Prop::Const`) baked in, the direct
//! children written in the same `ui!` nested, an empty comment for every
//! other child — and every widget built there is a `cloneNode(true)` of it,
//! patched with only its other properties, handlers and children. Widgets
//! built in code are created with DOM calls.
//!
//! The markup is the same in every theme: widgets carry their kind's class
//! and only the style properties `ui!` set, with theme colors as CSS
//! variables. The page's `serge.css` (linked by the production build,
//! injected here only when the page has none) picks light or dark from the
//! OS, or from `[data-theme]`.
#![cfg(target_arch = "wasm32")]

mod canvas;
mod text;
mod viewport;
pub use viewport::WebViewport;
mod exec;

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use hyve::Scope;
use hyve::state::{Signal, effect, on_cleanup, untrack};
use serge_core::content::highlighted_html;
use serge_core::css::{STYLESHEET_ID, stylesheet};
use serge_core::paint::track_frame_sources;
use serge_core::shape::{
    ITEM_MARKER, LIST_MARKER, REGION_MARKER, html_attributes, in_template, input_attribute,
    number_attribute, progress_fill_style, web_in_template,
};
use serge_core::{
    Attr, AttrValue, Element, Form, Handler, Kind, Node, PaintCtx, Part, Prop, Rect, Shape, Site,
    View, Widget,
};
use serge_style::{Palette, StyleProp, Theme, ThemeColor};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{Document, HtmlElement, HtmlInputElement};

pub use exec::WebExecutor;

fn document() -> Document {
    web_sys::window()
        .and_then(|w| w.document())
        .expect("serge: no document")
}

/// The built-in theme the page prefers (`prefers-color-scheme`).
pub fn preferred_theme() -> Theme {
    let dark = web_sys::window()
        .and_then(|w| w.match_media("(prefers-color-scheme: dark)").ok().flatten())
        .is_some_and(|m| m.matches());
    if dark { Theme::DARK } else { Theme::LIGHT }
}

/// Adds `serge.css` for `palette` unless the page has it: a build that
/// exports the app's pages links it in every page's head
/// (`<link id="serge-style">`), so this is the fallback for pages without
/// one (the dev server of an app without `static` routes, a custom shell).
fn install_styles(palette: &Palette) {
    let doc = document();
    if doc.get_element_by_id(STYLESHEET_ID).is_some() {
        return;
    }
    let style = doc.create_element("style").expect("style");
    style.set_id(STYLESHEET_ID);
    style.set_text_content(Some(&stylesheet(palette)));
    if let Some(head) = doc.head() {
        let _ = head.append_child(&style);
    }
}

struct Ctx {
    doc: Document,
    /// Templates by place.
    templates: RefCell<HashMap<Place, web_sys::Element>>,
    /// What each place's template holds, to check clones.
    baked: RefCell<HashMap<Place, Rc<Baked>>>,
    prerendered: RefCell<VecDeque<web_sys::Element>>,
    /// Elements created and cloned (tests).
    counts: std::cell::Cell<(u32, u32)>,
}

/// A place in the source (`Site` address) and the form of the widget built
/// there: a `Heading { level: h.level, .. }` in a loop is another element
/// for another level, so it has a template per level.
type Place = (usize, Form);

fn place(site: &Site, form: Form) -> Place {
    (std::ptr::from_ref(site) as usize, form)
}

/// A mounted UI.
pub struct Mounted {
    view: View,
    root: web_sys::Element,
    cx: Rc<Ctx>,
}

impl std::fmt::Debug for Mounted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mounted")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

/// How widgets were made so far: elements created with DOM calls (widgets
/// built in code, and each new template), and template clones.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DomStats {
    /// Elements created with `createElement` for widgets.
    pub created: u32,
    /// Widgets cloned from a template (`cloneNode(true)` of a whole place).
    pub cloned: u32,
    /// Templates (one per place in the source).
    pub templates: u32,
}

impl Mounted {
    /// How widgets were made so far.
    pub fn stats(&self) -> DomStats {
        let (created, cloned) = self.cx.counts.get();
        DomStats {
            created,
            cloned,
            templates: self.cx.templates.borrow().len() as u32,
        }
    }

    /// The element the UI is mounted in.
    pub fn root(&self) -> &web_sys::Element {
        &self.root
    }

    /// Unmounts: disposes the views (tasks and calls are cancelled) and
    /// removes the nodes.
    pub fn unmount(&self) {
        self.view.dispose();
        self.root.set_inner_html("");
    }
}

/// Installs the executor (once per page).
fn install_executor() {
    thread_local!(static DONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    if !DONE.with(|d| d.replace(true)) {
        serge_core::install_executor(Rc::new(WebExecutor));
    }
}

/// The server-rendered widget elements in `root`.
fn server_nodes(root: &web_sys::Element) -> VecDeque<web_sys::Element> {
    let nodes = root
        .query_selector_all("[data-serge-node]")
        .expect("fixed selector");
    (0..nodes.length())
        .filter_map(|i| nodes.item(i)?.dyn_into().ok())
        .collect()
}

fn prerendered(root: &web_sys::Element) -> VecDeque<web_sys::Element> {
    if !root.has_attribute("data-serge-prerendered") {
        return VecDeque::new();
    }
    let document_build = document()
        .query_selector("meta[name='serge-build']")
        .ok()
        .flatten()
        .and_then(|e| e.get_attribute("content"));
    if option_env!("SERGE_BUILD_ID").is_none()
        || document_build.as_deref() != option_env!("SERGE_BUILD_ID")
    {
        root.set_text_content(None);
        return VecDeque::new();
    }
    server_nodes(root)
}

/// Mounts `root()` into `container` under `scope`. Colors follow the page's
/// theme: the OS's light or dark, or `[data-theme]`.
pub fn mount(
    container: &web_sys::Element,
    scope: Scope,
    root: impl FnOnce() -> Element,
) -> Mounted {
    install_styles(&Palette::DEFAULT);
    let server = prerendered(container);
    mount_in(container, scope, server, root)
}

/// Like [`mount`] in `theme`: `container` gets `theme`'s CSS variables, so
/// theme colors in styles (`ThemeColor::Muted`) are `theme`'s inside it.
/// The markup inside is the same as in any other theme. Unmounting removes
/// the variables.
pub fn mount_with_theme(
    container: &web_sys::Element,
    scope: Scope,
    theme: Theme,
    root: impl FnOnce() -> Element,
) -> Mounted {
    install_styles(&Palette::DEFAULT);
    let server = prerendered(container);
    let html: &HtmlElement = container.unchecked_ref();
    let style = html.style();
    let names: Vec<String> = ThemeColor::ALL
        .iter()
        .map(|t| format!("--serge-{}", t.name()))
        .collect();
    for (name, t) in names.iter().zip(ThemeColor::ALL) {
        let _ = style.set_property(name, &theme.css_color(t));
    }
    let _ = style.set_property(
        "color-scheme",
        if theme.is_dark() { "dark" } else { "light" },
    );
    let m = mount_in(container, scope, server, root);
    let style = style.clone();
    m.view.owner().with(|| {
        on_cleanup(move || {
            for name in names.iter().map(String::as_str).chain(["color-scheme"]) {
                let _ = style.remove_property(name);
            }
        })
    });
    m
}

/// Mounts `root()` into `container`, adopting the server-rendered HTML
/// already in it (what `serge::ssr::render_element` wrote for the same
/// tree) instead of building new elements, as a page whose build matches
/// does. For tests of hydration.
pub fn hydrate(
    container: &web_sys::Element,
    scope: Scope,
    root: impl FnOnce() -> Element,
) -> Mounted {
    install_styles(&Palette::DEFAULT);
    let server = server_nodes(container);
    mount_in(container, scope, server, root)
}

fn mount_in(
    container: &web_sys::Element,
    scope: Scope,
    server: VecDeque<web_sys::Element>,
    root: impl FnOnce() -> Element,
) -> Mounted {
    install_executor();
    if !server.is_empty() {
        // The server's region markers: mounting puts its own in the same
        // places.
        remove_comments(container);
    }
    let cx = Rc::new(Ctx {
        doc: document(),
        templates: RefCell::default(),
        baked: RefCell::default(),
        prerendered: RefCell::new(server),
        counts: std::cell::Cell::new((0, 0)),
    });
    let view = View::root(scope);
    #[cfg(feature = "ionic")]
    view.owner().with(|| {
        let installed = serge_web_ionic::install(container);
        on_cleanup(move || drop(installed));
    });
    let parent: web_sys::Node = container.clone().into();
    view.run(|| {
        let el = untrack(root);
        mount_node(&cx, el.0, &parent, None, &view);
    });
    for node in cx.prerendered.take() {
        node.remove();
    }
    let _ = container.remove_attribute("data-serge-prerendered");
    Mounted {
        view,
        root: container.clone(),
        cx,
    }
}

/// Removes every comment under `node`.
fn remove_comments(node: &web_sys::Node) {
    let mut child = node.first_child();
    while let Some(c) = child {
        child = c.next_sibling();
        if c.node_type() == web_sys::Node::COMMENT_NODE {
            let _ = node.remove_child(&c);
        } else if c.node_type() == web_sys::Node::ELEMENT_NODE {
            remove_comments(&c);
        }
    }
}

/// The page's root element (`#serge-root`, created in `<body>` if missing).
pub fn page_root() -> web_sys::Element {
    let doc = document();
    if let Some(e) = doc.get_element_by_id("serge-root") {
        return e;
    }
    let e = doc.create_element("div").expect("div");
    e.set_id("serge-root");
    doc.body().expect("body").append_child(&e).expect("append");
    e
}

/// Runs an assembled app in the page: browser history, title, and the
/// router's screens in `#serge-root`. The app stays mounted for the page's
/// lifetime.
pub fn run(app: serge_router::Assembled) {
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&format!("serge: {info}").into());
    }));
    let doc = document();
    let title = follow_head_title(&app.title);
    apply_listed_paths(&doc, &app);
    let history = Rc::new(BrowserHistory);
    let app = app.with_history(history);
    let router = app.router();
    let on_pop = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| {
        router.set_location(&BrowserHistory::address());
    });
    if let Some(w) = web_sys::window() {
        let _ = w.add_event_listener_with_callback("popstate", on_pop.as_ref().unchecked_ref());
    }
    on_pop.forget();
    let scope = app.scope.clone();
    let root = page_root();
    install_styles(&app.palette);
    let mounted = mount(&root, scope, move || app.element());
    std::mem::forget(mounted);
    // No `Head` set a title: the app's.
    title.apply();
}

/// `document.title` as the page's `Head` nodes set it
/// (`docs/03-adapters-and-pipeline.md` §3.4): the title of the last `Head`
/// still mounted that names one, else the app's title. A hydrated page so
/// keeps the title the build gave it, and client navigation updates it.
#[doc(hidden)]
pub struct HeadTitle {
    titles: RefCell<Vec<(u64, String)>>,
    next: std::cell::Cell<u64>,
    fallback: String,
}

impl HeadTitle {
    /// Sets `document.title` from the titles now mounted.
    pub fn apply(&self) {
        let titles = self.titles.borrow();
        let title = titles
            .last()
            .map_or(self.fallback.as_str(), |t| t.1.as_str());
        if document().title() != title {
            document().set_title(title);
        }
    }
}

impl serge_core::HeadSink for HeadTitle {
    fn add(&self, head: Rc<serge_core::HeadSpec>) -> u64 {
        let id = self.next.get() + 1;
        self.next.set(id);
        if let Some(title) = &head.title {
            self.titles.borrow_mut().push((id, title.clone()));
            self.apply();
        }
        id
    }

    fn remove(&self, id: u64) {
        let had = self.titles.borrow().iter().any(|t| t.0 == id);
        if had {
            self.titles.borrow_mut().retain(|t| t.0 != id);
            self.apply();
        }
    }
}

/// Has `Head` nodes set `document.title` from now on, with `fallback` when
/// none names a title. [`run`] calls it; public for the browser tests.
#[doc(hidden)]
pub fn follow_head_title(fallback: &str) -> Rc<HeadTitle> {
    let sink = Rc::new(HeadTitle {
        titles: RefCell::new(Vec::new()),
        next: std::cell::Cell::new(0),
        fallback: fallback.to_owned(),
    });
    serge_core::set_head_sink(Some(sink.clone()));
    sink
}

/// The listed paths of parameterised `hydrate` routes, from the data block
/// the builder writes into the page (`docs/03-adapters-and-pipeline.md`
/// §3.2): only they match those routes here. Without the block (the dev
/// server of an app it does not export), every path of the pattern matches. [`run`] calls it; public for
/// the browser tests.
#[doc(hidden)]
pub fn apply_listed_paths(doc: &web_sys::Document, app: &serge_router::Assembled) {
    let Some(text) = doc
        .get_element_by_id("serge-listed")
        .filter(|e| e.get_attribute("type").as_deref() == Some("application/json"))
        .and_then(|e| e.text_content())
    else {
        return;
    };
    let Ok(listed) = js_sys::JSON::parse(&text) else {
        return;
    };
    let entries = js_sys::Object::entries(listed.unchecked_ref());
    for entry in entries.iter() {
        let entry: js_sys::Array = entry.unchecked_into();
        let (Some(pattern), paths) = (entry.get(0).as_string(), entry.get(1)) else {
            continue;
        };
        if !js_sys::Array::is_array(&paths) {
            continue;
        }
        let paths: js_sys::Array = paths.unchecked_into();
        app.set_listed_paths(&pattern, paths.iter().filter_map(|p| p.as_string()));
    }
}

/// The browser's history (`pushState`, `popstate`).
#[derive(Debug)]
pub struct BrowserHistory;

impl BrowserHistory {
    fn address() -> String {
        let loc = web_sys::window().expect("window").location();
        let path = loc.pathname().unwrap_or_else(|_| "/".into());
        let search = loc.search().unwrap_or_default();
        format!("{path}{search}")
    }
}

impl serge_router::History for BrowserHistory {
    fn current(&self) -> String {
        BrowserHistory::address()
    }
    fn push(&self, path: &str) {
        if let Ok(h) = web_sys::window().expect("window").history() {
            let _ = h.push_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(path));
        }
    }
    fn replace(&self, path: &str) {
        if let Ok(h) = web_sys::window().expect("window").history() {
            let _ = h.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(path));
        }
    }
    fn back(&self) -> Option<String> {
        if let Ok(h) = web_sys::window().expect("window").history() {
            let _ = h.back();
        }
        // `popstate` reports the new address.
        None
    }
    fn destination(&self, target: &str) -> serge_router::Destination {
        page_destination(target)
    }
    fn load(&self, address: &str) -> bool {
        web_sys::window()
            .expect("window")
            .location()
            .assign(address)
            .is_ok()
    }
    fn open_outside(&self, target: &str) {
        // Only what a `Link` may point at: never `javascript:` and the like.
        if let Some(href) = serge_core::link_href(target) {
            let _ = web_sys::window().expect("window").location().assign(&href);
        }
    }
}

/// Where `target` leads from this page: its path and query when the URL it
/// resolves to has the page's origin and no fragment, else outside (the
/// browser handles fragments; the router does not read them).
fn page_destination(target: &str) -> serge_router::Destination {
    use serge_router::Destination;
    let Some(href) = serge_core::link_href(target).filter(|h| !h.contains('#')) else {
        return Destination::Outside;
    };
    let location = web_sys::window().expect("window").location();
    let (Ok(base), Ok(origin)) = (location.href(), location.origin()) else {
        return Destination::Outside;
    };
    match web_sys::Url::new_with_base(&href, &base) {
        Ok(url) if url.origin() == origin => {
            Destination::App(format!("{}{}", url.pathname(), url.search()))
        }
        _ => Destination::Outside,
    }
}

/// Whether a click on a link goes to the router (`docs/03-adapters-and-pipeline.md`
/// §1.1, 링크 활성화): a primary-button click without Ctrl, Meta, Shift or
/// Alt (Alt-click downloads), on a link without `target` or `download`,
/// whose `href` has no fragment and resolves to an address of this origin
/// that the client router draws. Returns that address.
fn routed_click(e: &web_sys::Event, link: &web_sys::Element) -> Option<String> {
    let plain = e.dyn_ref::<web_sys::MouseEvent>().is_none_or(|m| {
        !(m.ctrl_key() || m.meta_key() || m.shift_key() || m.alt_key() || m.button() != 0)
    });
    if !plain || link.has_attribute("target") || link.has_attribute("download") {
        return None;
    }
    let href = link.get_attribute("href")?;
    match page_destination(&href) {
        serge_router::Destination::App(address) if serge_core::draws(&address) => Some(address),
        _ => None,
    }
}

fn insert(parent: &web_sys::Node, node: &web_sys::Node, before: Option<&web_sys::Node>) {
    let _ = parent.insert_before(node, before);
}

/// A pair of comment markers delimiting a dynamic range.
fn markers(
    cx: &Ctx,
    parent: &web_sys::Node,
    before: Option<&web_sys::Node>,
    what: &str,
) -> (web_sys::Node, web_sys::Node) {
    let start: web_sys::Node = cx.doc.create_comment(what).into();
    let end: web_sys::Node = cx.doc.create_comment(&format!("/{what}")).into();
    insert(parent, &start, before);
    insert(parent, &end, before);
    let (s, e) = (start.clone(), end.clone());
    on_cleanup(move || {
        remove_range(&s, &e);
        if let Some(p) = s.parent_node() {
            let _ = p.remove_child(&s);
        }
        if let Some(p) = e.parent_node() {
            let _ = p.remove_child(&e);
        }
    });
    (start, end)
}

/// Removes the nodes strictly between `start` and `end`.
fn remove_range(start: &web_sys::Node, end: &web_sys::Node) {
    let Some(parent) = start.parent_node() else {
        return;
    };
    while let Some(n) = start.next_sibling() {
        if n.is_same_node(Some(end)) {
            break;
        }
        let _ = parent.remove_child(&n);
    }
}

/// Moves `start..=end` before `before`.
fn move_range(start: &web_sys::Node, end: &web_sys::Node, before: &web_sys::Node) {
    let Some(parent) = before.parent_node() else {
        return;
    };
    let mut nodes = vec![start.clone()];
    let mut cur = start.next_sibling();
    while let Some(n) = cur {
        let last = n.is_same_node(Some(end));
        cur = n.next_sibling();
        nodes.push(n);
        if last {
            break;
        }
    }
    for n in nodes {
        let _ = parent.insert_before(&n, Some(before));
    }
}

fn mount_node(
    cx: &Rc<Ctx>,
    node: Node,
    parent: &web_sys::Node,
    before: Option<&web_sys::Node>,
    view: &View,
) {
    match node {
        Node::Empty => {}
        Node::Fragment(children) => {
            for c in children {
                mount_node(cx, c, parent, before, view);
            }
        }
        Node::Widget(w) => mount_widget(cx, *w, parent, before, view),
        Node::Text(text) => {
            let node = cx.doc.create_text_node("");
            insert(parent, &node, before);
            match text {
                Prop::Static(t) | Prop::Const(t) => node.set_data(&t),
                Prop::Dynamic(read) => {
                    let (v, node) = (view.clone(), node.clone());
                    effect(move || v.enter(|| node.set_data(&read())));
                }
            }
            on_cleanup(move || node.remove());
        }
        Node::Region(f) => {
            let (_, end) = markers(cx, parent, before, REGION_MARKER);
            let (cx, v, parent) = (cx.clone(), view.clone(), parent.clone());
            effect(move || {
                v.enter(|| {
                    let child = v.child();
                    let el = child.run(|| f());
                    child.run(|| untrack(|| mount_node(&cx, el.0, &parent, Some(&end), &child)));
                })
            });
        }
        Node::Keyed(k) => {
            let (_, end) = markers(cx, parent, before, LIST_MARKER);
            type Entry = (View, web_sys::Node, web_sys::Node, Rc<dyn std::any::Any>);
            let items: Rc<RefCell<HashMap<u64, Entry>>> = Rc::default();
            let (cx, v, parent) = (cx.clone(), view.clone(), parent.clone());
            effect(move || {
                v.enter(|| {
                    let list = (k.items)();
                    let mut alive = HashMap::with_capacity(list.len());
                    let mut order = Vec::with_capacity(list.len());
                    let mut items = items.borrow_mut();
                    for item in list {
                        let key = item.key;
                        let kept = match items.remove(&key) {
                            Some(e) if (item.same)(&*e.3, &*item.value) => Some(e),
                            Some((iv, _, _, _)) => {
                                iv.dispose();
                                None
                            }
                            None => None,
                        };
                        let entry = match kept {
                            Some(e) => e,
                            None => {
                                let build = item.build;
                                let iv = v.owner().with(|| v.child());
                                let (s, e) =
                                    iv.run(|| markers(&cx, &parent, Some(&end), ITEM_MARKER));
                                let el = untrack(|| iv.run(build));
                                iv.run(|| {
                                    untrack(|| mount_node(&cx, el.0, &parent, Some(&e), &iv))
                                });
                                (iv, s, e, item.value)
                            }
                        };
                        order.push((entry.1.clone(), entry.2.clone()));
                        alive.insert(key, entry);
                    }
                    for (_, (iv, _, _, _)) in items.drain() {
                        iv.dispose();
                    }
                    *items = alive;
                    // Put the items in order, last to first: each item ends
                    // right before the next one (or the list's end marker).
                    let mut anchor = end.clone();
                    for (s, e) in order.iter().rev() {
                        if !e
                            .next_sibling()
                            .is_some_and(|n| n.is_same_node(Some(&anchor)))
                        {
                            move_range(s, e, &anchor);
                        }
                        anchor = s.clone();
                    }
                })
            });
        }
        Node::Scoped(scope, inner) => {
            let v = view.child_in(&scope);
            v.run(|| mount_node(cx, *inner, parent, before, &v));
        }
    }
}

/// Listens for `event` on `target` while the current owner lives.
fn listen(
    target: &web_sys::EventTarget,
    event: &'static str,
    f: impl FnMut(web_sys::Event) + 'static,
) {
    let closure = Closure::<dyn FnMut(web_sys::Event)>::new(f);
    let _ = target.add_event_listener_with_callback(event, closure.as_ref().unchecked_ref());
    let t = target.clone();
    on_cleanup(move || {
        let _ = t.remove_event_listener_with_callback(event, closure.as_ref().unchecked_ref());
        drop(closure);
    });
}

/// A new element with a shape's fixed structure: tag, class, fixed
/// attributes and inner elements.
fn create(cx: &Ctx, shape: &Shape) -> web_sys::Element {
    let (c, k) = cx.counts.get();
    cx.counts.set((c + 1, k));
    let el = cx.doc.create_element(shape.tag).expect("create element");
    let _ = el.set_attribute("class", shape.class);
    for &(name, value) in shape.attrs {
        let _ = el.set_attribute(name, value);
    }
    if let Some(role) = shape.role {
        let _ = el.set_attribute("role", role);
    }
    for inner in shape.inner {
        let i = cx.doc.create_element(inner.tag).expect("create element");
        for &(name, value) in inner.attrs {
            let _ = i.set_attribute(name, value);
        }
        let _ = el.append_child(&i);
    }
    el
}

/// The parts of a widget's element its shape names.
struct Parts {
    kind: Kind,
    shape: Shape,
    /// The `<input>` holding value and state.
    input: Option<HtmlInputElement>,
    /// Where the text goes.
    text: Option<web_sys::Element>,
    /// The progress fill.
    fill: Option<web_sys::Element>,
}

/// The `i`th element child of `el`.
fn nth_element(el: &web_sys::Element, i: usize) -> Option<web_sys::Element> {
    let mut c = el.first_element_child();
    for _ in 0..i {
        c = c?.next_element_sibling();
    }
    c
}

fn part(el: &web_sys::Element, p: Part) -> Option<web_sys::Element> {
    match p {
        Part::None => None,
        Part::Element => Some(el.clone()),
        Part::Inner(i) => nth_element(el, i),
    }
}

fn parts(kind: Kind, shape: Shape, el: &web_sys::Element) -> Parts {
    Parts {
        kind,
        shape,
        input: part(el, shape.input).map(JsCast::unchecked_into),
        text: part(el, shape.text),
        fill: part(el, shape.fill),
    }
}

/// Whether an element from the server has the shape's inner elements.
fn has_inner(shape: &Shape, el: &web_sys::Element) -> bool {
    shape
        .inner
        .iter()
        .enumerate()
        .all(|(i, n)| nth_element(el, i).is_some_and(|c| c.tag_name().eq_ignore_ascii_case(n.tag)))
}

/// Sets the inline style to `css` when it differs; an empty one removes
/// the attribute.
fn set_style(el: &web_sys::Element, css: &str) {
    if css.is_empty() {
        if el.has_attribute("style") {
            let _ = el.remove_attribute("style");
        }
    } else if el.get_attribute("style").as_deref() != Some(css) {
        let _ = el.set_attribute("style", css);
    }
}

fn set_web(el: &web_sys::Element, class: &str, name: &str, v: &str) {
    if name == "class" {
        let _ = el.set_attribute("class", &format!("{class} {v}"));
    } else {
        let _ = el.set_attribute(name, v);
    }
}

/// The values a place's template was built with. Widgets built at a place
/// have the same values there (source literals and item paths), except a
/// generic parameter's `T::X`, which `ui!` cannot tell from an item path:
/// a clone applies the values that differ from these.
#[derive(Default)]
struct Baked {
    /// The style, when every style property is in the template.
    style: Option<Vec<StyleProp>>,
    /// Each attribute's value, when it is in the template.
    attrs: Vec<Option<AttrValue>>,
    /// Each `web::` attribute's value, when it is in the template.
    web: Vec<Option<String>>,
    /// The form of each child that is part of the template.
    children: Vec<Option<Form>>,
}

/// Whether `child` is written directly inside the widget at `site` (so it
/// is part of that place's template, in the form it had there).
fn inlined(child: &Widget, site: &Site) -> bool {
    child.site.is_some_and(|s| s.is_child_of(site))
}

/// The template for `w`'s place.
fn skeleton(cx: &Ctx, w: &Widget, site: &Site) -> web_sys::Element {
    let shape = w.shape();
    let el = create(cx, &shape);
    let parts = parts(w.kind, shape, &el);
    let mut baked = Baked::default();
    if w.style.iter().all(Prop::is_const) {
        let values: Vec<StyleProp> = w.style.iter().map(Prop::get).collect();
        set_style(&el, &serge_style::props_css(&values));
        baked.style = Some(values);
    }
    for (i, (a, p)) in w.attrs.iter().enumerate() {
        let v = in_template(w.kind, &w.attrs, i).then(|| p.get());
        if let Some(v) = &v {
            set_attr(&el, &parts, *a, v);
        }
        baked.attrs.push(v);
    }
    for (i, (name, p)) in w.web.iter().enumerate() {
        let v = web_in_template(&w.web, i).then(|| p.get());
        if let Some(v) = &v {
            set_web(&el, shape.class, name, v);
        }
        baked.web.push(v);
    }
    let content = part(&el, shape.content).unwrap_or_else(|| el.clone());
    for c in &w.children {
        let mut form = None;
        match c {
            Node::Widget(cw) if inlined(cw, site) => {
                let _ = content.append_child(&skeleton(cx, cw, cw.site.expect("inlined")));
                form = Some(cw.form);
            }
            Node::Text(Prop::Const(text)) => {
                let _ = content.append_child(&cx.doc.create_text_node(text));
            }
            _ => {
                let _ = content.append_child(&cx.doc.create_comment(""));
            }
        }
        baked.children.push(form);
    }
    cx.baked
        .borrow_mut()
        .insert(place(site, w.form), Rc::new(baked));
    el
}

fn mount_widget(
    cx: &Rc<Ctx>,
    w: Widget,
    parent: &web_sys::Node,
    before: Option<&web_sys::Node>,
    view: &View,
) {
    // Server and client traverse widgets in declaration order. Markers and
    // event handlers are installed by the same path used for a fresh mount.
    let shape = w.shape();
    let candidate = {
        let mut remaining = cx.prerendered.borrow_mut();
        let index = remaining.iter().position(|el| {
            el.parent_node()
                .is_some_and(|p| p.is_same_node(Some(parent)))
                && el.tag_name().eq_ignore_ascii_case(shape.tag)
                && el.get_attribute("data-serge-node").as_deref() == Some(shape.class)
        });
        index.and_then(|i| remaining.remove(i))
    };
    if let Some(el) = candidate {
        if has_inner(&shape, &el) {
            let _ = el.remove_attribute("data-serge-node");
            wire(cx, w, &el, Source::Server, view);
            insert(parent, &el, before);
            return;
        }
        el.remove();
    }
    let (el, source) = match w.site {
        Some(site) => {
            let key = place(site, w.form);
            let cached = cx.templates.borrow().get(&key).cloned();
            let template = match cached {
                Some(t) => t,
                None => {
                    let t = skeleton(cx, &w, site);
                    cx.templates.borrow_mut().insert(key, t.clone());
                    t
                }
            };
            let el: web_sys::Element = template
                .clone_node_with_deep(true)
                .expect("clone")
                .unchecked_into();
            let (c, k) = cx.counts.get();
            cx.counts.set((c, k + 1));
            (el, Source::Template(site))
        }
        None => (create(cx, &shape), Source::New),
    };
    wire(cx, w, &el, source, view);
    insert(parent, &el, before);
}

/// Where the element of a widget came from.
#[derive(Clone, Copy)]
enum Source {
    /// The server's HTML.
    Server,
    /// `createElement`.
    New,
    /// A clone of its place's template.
    Template(&'static Site),
}

/// Applies `w` to `el`: everything on a new element or the server's, or
/// only what its place's template does not hold on a clone.
fn wire(cx: &Rc<Ctx>, w: Widget, el: &web_sys::Element, source: Source, view: &View) {
    let shape = w.shape();
    let site = match source {
        Source::Template(site) => Some(site),
        Source::Server | Source::New => None,
    };
    let Widget {
        kind,
        form,
        style,
        attrs,
        handlers,
        web,
        cursor: _,
        children,
        site: _,
    } = w;
    let class = shape.class;
    let html: HtmlElement = el.clone().unchecked_into();
    let parts = Rc::new(parts(kind, shape, el));
    let cloned = site.is_some();

    // Style and attributes in the order server rendering writes them
    // (`serge_core::shape::in_template`): what a template holds, then the
    // rest. A clone has the first part from its template.
    let text_target =
        if children.is_empty() && attrs.iter().filter(|(a, _)| *a == Attr::Text).count() == 1 {
            parts.text.as_ref()
        } else {
            None
        };
    let style_in_template = style.iter().all(Prop::is_const);
    let attr_first: Vec<bool> = (0..attrs.len())
        .map(|i| in_template(kind, &attrs, i))
        .collect();
    let web_first: Vec<bool> = (0..web.len()).map(|i| web_in_template(&web, i)).collect();
    let mut attrs: Vec<_> = attrs.into_iter().map(Some).collect();
    let mut web: Vec<_> = web.into_iter().map(Some).collect();
    let style = Rc::new(style);
    // Inline style: only the properties `ui!` set, the same in every theme,
    // written when it differs (an adopted element keeps the server's).
    let apply_style = |html: &HtmlElement| {
        let style = style.clone();
        if style.iter().any(Prop::is_dynamic) {
            let (v, html) = (view.clone(), html.clone());
            effect(move || v.enter(|| set_style(&html, &Widget::style_css(&style))));
        } else {
            set_style(html, &Widget::style_css(&style));
        }
    };
    // A clone has its template's values: it applies only those that
    // differ (a generic parameter's `T::X`).
    let baked = site.and_then(|s| cx.baked.borrow().get(&place(s, form)).cloned());
    for first in [true, false] {
        let template = if first && cloned {
            baked.as_deref()
        } else {
            None
        };
        if first && cloned && template.is_none() {
            continue;
        }
        if style_in_template == first {
            let same = template.and_then(|b| b.style.as_ref()).is_some_and(|v| {
                v.len() == style.len() && v.iter().zip(style.iter()).all(|(a, p)| *a == p.get())
            });
            if !same {
                apply_style(&html);
            }
        }
        for (i, slot) in attrs.iter_mut().enumerate() {
            if attr_first[i] != first {
                continue;
            }
            let Some((a, p)) = slot.take() else { continue };
            if let Some(b) = template
                && b.attrs.get(i).and_then(Option::as_ref) == Some(&p.get())
            {
                continue;
            }
            if a == Attr::Text
                && let (Some(target), Prop::Dynamic(read)) = (text_target, &p)
            {
                let mut slot = text::TextSlot::adopt(target, &cx.doc);
                let read = read.clone();
                let view = view.clone();
                effect(move || view.enter(|| slot.rebuild(read())));
                continue;
            }
            // `open` is where a disclosure starts: one from the server may
            // have been opened or closed by its reader before this.
            if a == Attr::Open && matches!(source, Source::Server) {
                if let Prop::Dynamic(f) = p {
                    let (v, el, parts) = (view.clone(), el.clone(), parts.clone());
                    let mut first = true;
                    effect(move || {
                        let open = v.enter(|| f());
                        if !std::mem::replace(&mut first, false) {
                            set_attr(&el, &parts, a, &open);
                        }
                    });
                }
                continue;
            }
            let set = {
                let el = el.clone();
                let parts = parts.clone();
                move |v: AttrValue| set_attr(&el, &parts, a, &v)
            };
            match p {
                Prop::Static(v) | Prop::Const(v) => set(v),
                Prop::Dynamic(f) => {
                    let v = view.clone();
                    effect(move || v.enter(|| set(f())));
                }
            }
        }
        for (i, slot) in web.iter_mut().enumerate() {
            if web_first[i] != first {
                continue;
            }
            let Some((name, p)) = slot.take() else {
                continue;
            };
            if let Some(b) = template
                && b.web.get(i).and_then(Option::as_ref) == Some(&p.get())
            {
                continue;
            }
            let set = {
                let el = el.clone();
                move |v: String| set_web(&el, class, name, &v)
            };
            match p {
                Prop::Static(v) | Prop::Const(v) => set(v),
                Prop::Dynamic(f) => {
                    let v = view.clone();
                    effect(move || v.enter(|| set(f())));
                }
            }
        }
    }

    // Events.
    let target: web_sys::EventTarget = el.clone().into();
    for h in handlers {
        let v = view.clone();
        match h {
            Handler::Clicked(f) => listen(&target, "click", move |_| v.run(|| f())),
            Handler::ChangedNum(f) => {
                let i = parts.input.clone().expect("slider input");
                listen(&target, "input", move |_| {
                    let x = i.value_as_number() as f32;
                    v.run(|| f(x));
                });
            }
            Handler::ChangedText(f) => {
                let i = parts.input.clone().expect("text input");
                listen(&target, "input", move |_| {
                    let x = i.value();
                    v.run(|| f(x));
                });
            }
            Handler::ChangedBool(f) => {
                let i = parts.input.clone().expect("checkbox");
                let t: web_sys::EventTarget = i.clone().into();
                listen(&t, "change", move |_| {
                    let x = i.checked();
                    v.run(|| f(x));
                });
            }
            Handler::Submitted(f) => listen(&target, "keydown", move |e| {
                let enter = e
                    .dyn_ref::<web_sys::KeyboardEvent>()
                    .is_some_and(|k| k.key() == "Enter" && !k.is_composing());
                if enter {
                    e.prevent_default();
                    v.run(|| f());
                }
            }),
            Handler::Viewport(producer) => viewport::mount(el, producer, view),
            Handler::Paint(paint) => {
                canvas::mount(el, view, paint);
            }
        }
    }
    if kind == Kind::Link {
        let el2 = el.clone();
        let v = view.clone();
        listen(&target, "click", move |e| {
            // Every other click is the browser's: other origins, `mailto:`,
            // `#anchor`, modified clicks, and addresses the client does
            // not draw (a `static` page, the server's 404).
            if let Some(address) = routed_click(&e, &el2) {
                e.prevent_default();
                v.run(|| serge_core::navigate(&address));
            }
        });
    }

    let e2 = el.clone();
    on_cleanup(move || e2.remove());

    if children.is_empty() {
        return;
    }
    if cfg!(debug_assertions) {
        for c in &children {
            if let Node::Widget(c) = c
                && let Some(problem) = kind.misplaced(c.kind)
            {
                serge_core::warn_once(|| problem);
            }
        }
    }
    let node: web_sys::Node = part(el, shape.content).unwrap_or_else(|| el.clone()).into();
    match site {
        // The template has a node per child: the inlined widget's element,
        // a literal's text, or an empty comment that the child is mounted
        // before.
        Some(site) => {
            let mut slot = node.first_child();
            if shape.content == Part::Element {
                for _ in 0..shape.inner.len() {
                    slot = slot.and_then(|n| n.next_sibling());
                }
            }
            for (i, c) in children.into_iter().enumerate() {
                let here = slot.expect("a template node per child");
                slot = here.next_sibling();
                let form = baked.as_ref().and_then(|b| b.children.get(i).copied());
                match c {
                    // In another form than the template's (another level of
                    // heading) it is another element.
                    Node::Widget(cw) if inlined(&cw, site) && form == Some(Some(cw.form)) => {
                        let s = Source::Template(cw.site.expect("inlined"));
                        wire(cx, *cw, here.unchecked_ref(), s, view);
                    }
                    Node::Text(Prop::Const(_)) => {}
                    other => {
                        mount_node(cx, other, &node, Some(&here), view);
                        let _ = node.remove_child(&here);
                    }
                }
            }
        }
        None => {
            // The parser joins neighbouring texts and drops empty ones, so
            // the server's cannot be matched to the pieces they came from.
            if matches!(source, Source::Server) && kind.is_rich() {
                remove_texts(&node);
            }
            for c in children {
                mount_node(cx, c, &node, None, view);
            }
        }
    }
}

/// Removes the texts directly in `node`.
fn remove_texts(node: &web_sys::Node) {
    let mut child = node.first_child();
    while let Some(c) = child {
        child = c.next_sibling();
        if c.node_type() == web_sys::Node::TEXT_NODE {
            let _ = node.remove_child(&c);
        }
    }
}

fn set_attr(el: &web_sys::Element, parts: &Parts, a: Attr, v: &AttrValue) {
    let input = parts.input.as_ref();
    match a {
        // Server rendering leaves out the text of a shape without a part
        // for it (a document's title).
        Attr::Text => {
            if let Some(text) = &parts.text {
                text.set_text_content(Some(v.as_str()));
            }
        }
        Attr::Tokens => {
            if let (AttrValue::Tokens(tokens), Some(code)) = (v, &parts.text) {
                let html = highlighted_html(tokens);
                // The server's code stays as it is.
                if code.inner_html() != html {
                    code.set_inner_html(&html);
                }
            }
        }
        // Live state is the property; the attribute is written too, so the
        // element serializes as server rendering wrote it.
        Attr::Checked => {
            if let Some(i) = input {
                if v.as_bool() != i.has_attribute("checked") {
                    let _ = i.toggle_attribute("checked");
                }
                i.set_checked(v.as_bool());
            }
        }
        Attr::Value if parts.fill.is_some() => {
            if let Some(fill) = &parts.fill {
                set_style(fill, &progress_fill_style(v.as_num()));
            }
        }
        Attr::InputText => {
            if let Some(i) = input {
                if i.get_attribute("value").as_deref() != Some(v.as_str()) {
                    let _ = i.set_attribute("value", v.as_str());
                }
                if i.value() != v.as_str() {
                    i.set_value(v.as_str());
                }
            }
        }
        Attr::Placeholder => {
            if let Some(i) = input {
                let _ = i.set_attribute("placeholder", v.as_str());
            }
        }
        Attr::Value => {
            if let Some(i) = input {
                let s = number_attribute(a, v.as_num());
                if i.get_attribute("value").as_deref() != Some(s.as_str()) {
                    let _ = i.set_attribute("value", &s);
                }
                if i.value() != s {
                    i.set_value(&s);
                }
            }
        }
        Attr::Min | Attr::Max | Attr::Step => {
            if let (Some(i), Some(name)) = (input, input_attribute(a)) {
                let _ = i.set_attribute(name, &number_attribute(a, v.as_num()));
            }
        }
        // The same decision server rendering made for an adopted element; a
        // rejected target also removes an earlier, accepted one.
        Attr::Href => match serge_core::link_href(v.as_str()) {
            Some(href) => {
                let _ = el.set_attribute("href", &href);
            }
            None => {
                let _ = el.remove_attribute("href");
            }
        },
        Attr::Disabled => {
            if v.as_bool() {
                let _ = el.set_attribute("disabled", "");
            } else {
                let _ = el.remove_attribute("disabled");
            }
        }
        _ => {
            if cfg!(debug_assertions)
                && let Some(problem) = parts.kind.attribute_problem(&parts.shape, a, v)
            {
                serge_core::warn_once(|| problem);
            }
            let (target, values) = html_attributes(&parts.shape, a, v);
            let Some(el) = part(el, target) else { return };
            for (name, value) in values {
                match value {
                    Some(v) if el.get_attribute(name).as_deref() == Some(v.as_str()) => {}
                    Some(v) => {
                        let _ = el.set_attribute(name, &v);
                    }
                    None => {
                        let _ = el.remove_attribute(name);
                    }
                }
            }
        }
    }
}

/// What canvases need from the frame loop.
pub(crate) struct CanvasFrame {
    pub(crate) bounds: Signal<Rect>,
    pub(crate) tick: Signal<u64>,
}

pub(crate) fn paint_into(
    v: &View,
    paint: &serge_core::PaintFn,
    canvas: &web_sys::HtmlCanvasElement,
    f: &CanvasFrame,
    sources: &RefCell<Vec<(serge_core::FrameSource, u64)>>,
) {
    v.enter(|| {
        let b = f.bounds.get();
        let _ = f.tick.get();
        if b.width <= 0.0 || b.height <= 0.0 {
            return;
        }
        let mut ctx = PaintCtx::new(b.width, b.height);
        let ((), found) = track_frame_sources(|| paint(ctx.bounds(), &mut ctx));
        *sources.borrow_mut() = found;
        canvas::draw(canvas, b, &ctx.into_commands());
    });
}
