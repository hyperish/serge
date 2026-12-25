use hyve::Scope;
use serge_core::shape::{
    ITEM_MARKER, LIST_MARKER, REGION_MARKER, html_attributes, in_template, input_attribute,
    number_attribute, progress_fill_style, web_in_template,
};
use serge_core::{
    Attr, AttrValue, Element, Executor, Handler, Kind, LocalFuture, Node, Part, Prop, Shape,
    TaskHandle, View, Widget,
};
use std::rc::Rc;

/// Escapes an HTML text node or quoted attribute.
pub fn escape_html(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Escapes an HTML text node. Quotes are only special in attributes, and a
/// page of code has many.
fn escape_text(value: &str, out: &mut String) {
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
}

struct ServerExecutor;
impl Executor for ServerExecutor {
    // Client mount effects run when the browser mounts. An SSR handler loads
    // request data before it builds the view.
    fn spawn(&self, _: LocalFuture) -> TaskHandle {
        TaskHandle::new(|| {})
    }
}

struct Root(View);
impl Drop for Root {
    fn drop(&mut self) {
        self.0.dispose()
    }
}

/// Renders a request-local view tree on this thread. The host owns the parent
/// scope and the request's I/O. Dynamic properties are evaluated once.
///
/// The HTML is the same in every theme: widgets carry their kind's class and
/// only the style properties their `ui!` set, with theme colors as CSS
/// variables, so the page's `serge.css` decides light or dark.
pub fn render_element(scope: &Scope, make: impl FnOnce() -> Element) -> String {
    let root = Root(View::root(scope.child()));
    serge_core::with_executor(Rc::new(ServerExecutor), || {
        root.0.run(|| {
            let mut out = String::new();
            render(make().0, &root.0, None, &mut out);
            out
        })
    })
}

/// `parent` is the widget the node is directly in, through regions, lists
/// and components.
fn render(node: Node, view: &View, parent: Option<Kind>, out: &mut String) {
    match node {
        Node::Empty => (),
        Node::Text(text) => escape_text(&text.get(), out),
        Node::Fragment(nodes) => {
            for n in nodes {
                render(n, view, parent, out);
            }
        }
        // The comment markers the DOM keeps around reactive ranges, so the
        // server's HTML is the bytes the browser builds.
        Node::Region(f) => {
            marker(out, REGION_MARKER, false);
            let child = view.child();
            child.run(|| render(f().0, &child, parent, out));
            marker(out, REGION_MARKER, true);
        }
        Node::Keyed(list) => {
            marker(out, LIST_MARKER, false);
            for item in (list.items)() {
                marker(out, ITEM_MARKER, false);
                let child = view.child();
                child.run(|| render((item.build)().0, &child, parent, out));
                marker(out, ITEM_MARKER, true);
            }
            marker(out, LIST_MARKER, true);
        }
        Node::Scoped(scope, n) => {
            let child = view.child_in(&scope);
            child.run(|| render(*n, &child, parent, out));
        }
        Node::Widget(w) => {
            if let Some(problem) = parent.and_then(|p| p.misplaced(w.kind)) {
                serge_core::warn_once(|| problem);
            }
            render_widget(*w, view, out);
        }
    }
}

fn marker(out: &mut String, name: &str, end: bool) {
    out.push_str(if end { "<!--/" } else { "<!--" });
    out.push_str(name);
    out.push_str("-->");
}

/// Attributes in the order a DOM gets them: setting a name that is there
/// keeps its place, so the markup matches what the browser serializes.
#[derive(Default)]
struct Attributes(Vec<(&'static str, String)>);

impl Attributes {
    fn of(fixed: &[(&'static str, &'static str)]) -> Attributes {
        Attributes(fixed.iter().map(|&(k, v)| (k, v.to_owned())).collect())
    }

    fn set(&mut self, name: &'static str, value: String) {
        match self.0.iter_mut().find(|(k, _)| *k == name) {
            Some(entry) => entry.1 = value,
            None => self.0.push((name, value)),
        }
    }

    fn remove(&mut self, name: &str) {
        self.0.retain(|(k, _)| *k != name);
    }

    fn put(&mut self, name: &'static str, value: Option<String>) {
        match value {
            Some(v) => self.set(name, v),
            None => self.remove(name),
        }
    }

    fn write(&self, out: &mut String) {
        for (k, v) in &self.0 {
            out.push(' ');
            out.push_str(k);
            out.push_str("=\"");
            out.push_str(&escape_html(v));
            out.push('"');
        }
    }
}

/// The attributes of `part`: the widget's element or one of its inner
/// elements.
fn part<'a>(
    element: &'a mut Attributes,
    inner: &'a mut [Attributes],
    part: Part,
) -> Option<&'a mut Attributes> {
    match part {
        Part::None => None,
        Part::Element => Some(element),
        Part::Inner(i) => inner.get_mut(i),
    }
}

fn render_widget(mut w: Widget, view: &View, out: &mut String) {
    let shape = w.shape();
    let mut attributes = Attributes::of(&[("class", shape.class)]);
    for &(k, v) in shape.attrs {
        attributes.set(k, v.to_owned());
    }
    if let Some(role) = shape.role {
        attributes.set("role", role.to_owned());
    }
    let mut inner: Vec<Attributes> = shape
        .inner
        .iter()
        .map(|i| Attributes::of(i.attrs))
        .collect();
    // The order the DOM applies them in (`serge_core::shape::in_template`):
    // what a template holds, then the rest.
    let style_first = w.style.iter().all(Prop::is_const);
    let mut text = String::new();
    for first in [true, false] {
        if style_first == first {
            let style = Widget::style_css(&w.style);
            if !style.is_empty() {
                attributes.set("style", style);
            }
        }
        for (i, (attr, value)) in w.attrs.iter().enumerate() {
            if in_template(w.kind, &w.attrs, i) == first {
                apply(
                    w.kind,
                    *attr,
                    value.get(),
                    shape,
                    &mut attributes,
                    &mut inner,
                    &mut text,
                );
            }
        }
        for (i, (name, value)) in w.web.iter().enumerate() {
            if web_in_template(&w.web, i) != first {
                continue;
            }
            match *name {
                "class" => attributes.set("class", format!("{} {}", shape.class, value.get())),
                "id" | "title" | "aria-label" | "aria-hidden" | "aria-modal" | "tabindex"
                | "role" => attributes.set(name, value.get()),
                _ => (),
            }
        }
    }
    if w.kind == Kind::Canvas
        && let Some(viewport) = w.handlers.iter().find_map(|handler| match handler {
            Handler::Viewport(viewport) => Some(viewport),
            _ => None,
        })
    {
        attributes.set("role", "img".into());
        attributes.set("aria-label", viewport.label().into());
        attributes.set("tabindex", "0".into());
    }
    attributes.set("data-serge-node", shape.class.to_owned());
    out.push('<');
    out.push_str(shape.tag);
    attributes.write(out);
    out.push('>');
    if shape.is_void() {
        return;
    }
    for (i, (el, a)) in shape.inner.iter().zip(&inner).enumerate() {
        out.push('<');
        out.push_str(el.tag);
        a.write(out);
        out.push('>');
        if el.tag == "input" {
            continue;
        }
        if shape.text == Part::Inner(i) {
            escape_text(&text, out);
        }
        if shape.content == Part::Inner(i) {
            for n in std::mem::take(&mut w.children) {
                render(n, view, Some(w.kind), out);
            }
        }
        out.push_str("</");
        out.push_str(el.tag);
        out.push('>');
    }
    if shape.text == Part::Element {
        escape_text(&text, out);
    }
    for n in w.children {
        render(n, view, Some(w.kind), out);
    }
    out.push_str("</");
    out.push_str(shape.tag);
    out.push('>');
}

/// Applies one widget attribute to the part of the shape that holds it.
fn apply(
    kind: Kind,
    attr: Attr,
    v: AttrValue,
    shape: Shape,
    attributes: &mut Attributes,
    inner: &mut [Attributes],
    text: &mut String,
) {
    match attr {
        Attr::Text => *text = v.as_str().to_owned(),
        Attr::Value if shape.fill != Part::None => {
            if let Some(a) = part(attributes, inner, shape.fill) {
                a.set("style", progress_fill_style(v.as_num()));
            }
        }
        Attr::Checked => {
            if let Some(a) = part(attributes, inner, shape.input) {
                if v.as_bool() {
                    a.set("checked", String::new());
                } else {
                    a.remove("checked");
                }
            }
        }
        Attr::Value | Attr::Min | Attr::Max | Attr::Step | Attr::InputText | Attr::Placeholder => {
            if let (Some(a), Some(name)) =
                (part(attributes, inner, shape.input), input_attribute(attr))
            {
                let value = match attr {
                    Attr::InputText | Attr::Placeholder => v.as_str().to_owned(),
                    _ => number_attribute(attr, v.as_num()),
                };
                a.set(name, value);
            }
        }
        // The same decision the DOM makes when it adopts this element.
        Attr::Href => match serge_core::link_href(v.as_str()) {
            Some(href) => attributes.set("href", href),
            None => attributes.remove("href"),
        },
        Attr::Disabled => {
            if v.as_bool() {
                attributes.set("disabled", String::new());
            } else {
                attributes.remove("disabled");
            }
        }
        _ => {
            if let Some(problem) = kind.attribute_problem(&shape, attr, &v) {
                serge_core::warn_once(|| problem);
            }
            let (target, values) = html_attributes(&shape, attr, &v);
            if let Some(a) = part(attributes, inner, target) {
                for (name, value) in values {
                    a.put(name, value);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serge_core::viewport::Viewport;

    #[test]
    fn viewport_is_labelled_before_client_hydration() {
        let output = render_element(&Scope::root(), || Viewport::new("A & B").element([]));
        assert!(output.contains("aria-label=\"A &amp; B\""));
        assert!(output.contains("role=\"img\""));
    }

    fn link(to: &str) -> String {
        use serge_core::builder::{Build, Dyn, Lit};
        use serge_core::widgets::Link;
        let to = to.to_owned();
        render_element(&Scope::root(), move || {
            Link::__new()
                .to(Dyn(move || to.clone()))
                .__text(Lit("Open"))
                .build()
        })
    }

    #[test]
    fn link_renders_no_script_or_data_url() {
        // What a browser reads as these schemes (WHATWG URL: leading C0
        // controls and spaces are stripped, tabs and newlines removed
        // anywhere, the scheme is case-insensitive).
        let mut targets = vec![
            "javascript:alert(1)".to_owned(),
            "JavaScript:alert(1)".to_owned(),
            "java\tscr\nipt\r:alert(1)".to_owned(),
            "javascript:alert(1)\u{0} ".to_owned(),
            "data:text/html,<script>alert(1)</script>".to_owned(),
            "vbscript:msgbox(1)".to_owned(),
            "blob:https://example.com/0".to_owned(),
            "file:///etc/passwd".to_owned(),
        ];
        targets.extend((0..=0x20u8).map(|b| format!("{}javascript:alert(1)", b as char)));
        for to in targets {
            let html = link(&to);
            assert!(!html.contains(" href="), "{to:?} rendered {html}");
        }
    }

    #[test]
    fn link_href_is_the_value_the_dom_sets() {
        for to in [
            "about",
            "notes/1",
            "/projects/7?tab=files&x=\"1\"",
            "#top",
            " https://example.com/\t",
            "mailto:a@example.com",
            "javascript:alert(1)",
            "data:text/html,x",
        ] {
            let html = link(to);
            match serge_core::link_href(to) {
                Some(href) => assert!(
                    html.contains(&format!(" href=\"{}\"", escape_html(&href))),
                    "{to:?} rendered {html}"
                ),
                None => assert!(!html.contains(" href="), "{to:?} rendered {html}"),
            }
        }
        assert!(link("notes/1").contains(" href=\"notes/1\""));
    }
}
