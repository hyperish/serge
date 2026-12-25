//! The HTML shape of each built-in widget, read by both web renderers: the
//! browser (`serge-web-dom`) and the server (`serge-web-ssr`). A widget is
//! one element with a class, fixed attributes and fixed inner elements;
//! its attributes go to the parts the shape names (`docs/02-architecture.md`
//! §2 "스타일 출력의 자리"). The properties fixed when a widget is built
//! ([`Form`]) choose among a kind's elements: `<h1>`–`<h6>`, `<main>`,
//! `<th>`.

use crate::element::{Attr, AttrValue, Kind, Widget};
use crate::form::{CellHeader, Form, TextVariant};

/// How a widget kind is written in HTML.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shape {
    /// The element (`div`, `button`, `input`, …).
    pub tag: &'static str,
    /// Its class (`serge-text`, …), also the kind's CSS rule.
    pub class: &'static str,
    /// Attributes every widget of the kind has, in this order, right after
    /// `class` (`type="button"`).
    pub attrs: &'static [(&'static str, &'static str)],
    /// The `role` attribute, right after `attrs`, when the widget has a role
    /// its element does not have by itself.
    pub role: Option<&'static str>,
    /// Elements inside it before its children (a checkbox's input and
    /// label, a progress bar's fill).
    pub inner: &'static [Inner],
    /// The part its children are in: the element itself, after `inner`, or
    /// an inner element (the `<table>` inside its scrolling box).
    pub content: Part,
    /// The part its accessible name goes on, or [`Part::None`] when its
    /// element may not be named (a plain `<div>`: WAI-ARIA 1.2 §5.2.8.6).
    pub name: Part,
    /// Where the widget's text (`Attr::Text`) goes.
    pub text: Part,
    /// The `<input>` that holds the widget's value, state, range and
    /// placeholder.
    pub input: Part,
    /// The progress fill, sized by the widget's value
    /// ([`progress_fill_style`]).
    pub fill: Part,
}

/// A fixed element inside a widget's element.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Inner {
    /// The element.
    pub tag: &'static str,
    /// Its attributes, in this order.
    pub attrs: &'static [(&'static str, &'static str)],
}

/// A part of a widget's HTML.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    /// Not there.
    None,
    /// The widget's element itself.
    Element,
    /// The inner element at this index ([`Shape::inner`]).
    Inner(usize),
}

impl Shape {
    /// Whether the element has no content (`<input>`): no text, no
    /// children, no closing tag.
    pub const fn is_void(&self) -> bool {
        matches!(self.tag.as_bytes(), b"input" | b"img" | b"hr" | b"br")
    }
}

const NONE: &[(&str, &str)] = &[];

const fn shape(tag: &'static str, class: &'static str) -> Shape {
    Shape {
        tag,
        class,
        attrs: NONE,
        role: None,
        inner: &[],
        content: Part::Element,
        name: Part::None,
        text: Part::None,
        input: Part::None,
        fill: Part::None,
    }
}

impl Kind {
    /// Every built-in widget kind.
    pub const ALL: [Kind; 33] = [
        Kind::View,
        Kind::Stack,
        Kind::Card,
        Kind::Text,
        Kind::Button,
        Kind::Slider,
        Kind::Input,
        Kind::Checkbox,
        Kind::Canvas,
        Kind::ProgressBar,
        Kind::Link,
        Kind::Heading,
        Kind::Paragraph,
        Kind::Strong,
        Kind::Em,
        Kind::Code,
        Kind::Span,
        Kind::CodeBlock,
        Kind::List,
        Kind::ListItem,
        Kind::Image,
        Kind::Table,
        Kind::TableHead,
        Kind::TableBody,
        Kind::TableRow,
        Kind::TableCell,
        Kind::Disclosure,
        Kind::SkipLink,
        Kind::Prose,
        Kind::Quote,
        Kind::Rule,
        Kind::Strike,
        Kind::Break,
    ];

    /// The widget's HTML shape in its plain form ([`Kind::shape_as`]).
    pub const fn shape(self) -> Shape {
        self.shape_as(Form {
            role: None,
            level: 0,
            variant: TextVariant::Body,
            ordered: false,
            header: None,
            mixed: false,
        })
    }

    /// The HTML shape of a widget of this kind built with `form`, the one
    /// table both web renderers read.
    pub const fn shape_as(self, form: Form) -> Shape {
        let mut s = self.plain_shape();
        match self {
            Kind::Heading => {
                s.tag = match form.level {
                    0 | 1 => "h1",
                    2 => "h2",
                    3 => "h3",
                    4 => "h4",
                    5 => "h5",
                    _ => "h6",
                }
            }
            Kind::Text => {
                s.class = match form.variant {
                    TextVariant::Lead => "serge-text serge-lead",
                    TextVariant::Body => "serge-text",
                    TextVariant::Small => "serge-text serge-small",
                    TextVariant::Caption => "serge-text serge-caption",
                }
            }
            Kind::Paragraph => {
                s.class = match form.variant {
                    TextVariant::Lead => "serge-paragraph serge-lead",
                    TextVariant::Body => "serge-paragraph",
                    TextVariant::Small => "serge-paragraph serge-small",
                    TextVariant::Caption => "serge-paragraph serge-caption",
                }
            }
            Kind::Link if form.mixed => s.class = "serge-link serge-mixed",
            Kind::List if form.ordered => s.tag = "ol",
            Kind::TableCell => match form.header {
                Some(CellHeader::Column) => {
                    s.tag = "th";
                    s.attrs = &[("scope", "col")];
                }
                Some(CellHeader::Row) => {
                    s.tag = "th";
                    s.attrs = &[("scope", "row")];
                }
                None => {}
            },
            _ => {}
        }
        if let Some(role) = form.role {
            // A role gives any element a name; a container becomes the
            // element that has the role.
            if matches!(s.name, Part::None) {
                s.name = Part::Element;
            }
            match (self, role.element()) {
                (Kind::View | Kind::Stack | Kind::Card, Some(tag)) => s.tag = tag,
                _ => s.role = Some(role.aria()),
            }
        }
        s
    }

    const fn plain_shape(self) -> Shape {
        match self {
            Kind::View => shape("div", "serge-view"),
            Kind::Stack => shape("div", "serge-stack"),
            Kind::Card => shape("div", "serge-card"),
            Kind::Text => Shape {
                text: Part::Element,
                ..shape("div", "serge-text")
            },
            Kind::Button => Shape {
                attrs: &[("type", "button")],
                name: Part::Element,
                text: Part::Element,
                ..shape("button", "serge-button")
            },
            Kind::Slider => Shape {
                attrs: &[("type", "range"), ("step", "any")],
                name: Part::Element,
                input: Part::Element,
                ..shape("input", "serge-slider")
            },
            Kind::Input => Shape {
                attrs: &[("type", "text")],
                name: Part::Element,
                input: Part::Element,
                ..shape("input", "serge-input")
            },
            Kind::Checkbox => Shape {
                inner: &[
                    Inner {
                        tag: "input",
                        attrs: &[("type", "checkbox")],
                    },
                    Inner {
                        tag: "span",
                        attrs: NONE,
                    },
                ],
                name: Part::Inner(0),
                text: Part::Inner(1),
                input: Part::Inner(0),
                ..shape("label", "serge-checkbox")
            },
            Kind::Canvas => shape("div", "serge-canvas"),
            Kind::ProgressBar => Shape {
                inner: &[Inner {
                    tag: "div",
                    attrs: NONE,
                }],
                fill: Part::Inner(0),
                ..shape("div", "serge-progress")
            },
            Kind::Link => Shape {
                name: Part::Element,
                text: Part::Element,
                ..shape("a", "serge-link")
            },
            Kind::Heading => Shape {
                name: Part::Element,
                text: Part::Element,
                ..shape("h1", "serge-heading")
            },
            Kind::Paragraph => Shape {
                text: Part::Element,
                ..shape("p", "serge-paragraph")
            },
            Kind::Strong => Shape {
                text: Part::Element,
                ..shape("strong", "serge-strong")
            },
            Kind::Em => Shape {
                text: Part::Element,
                ..shape("em", "serge-em")
            },
            Kind::Code => Shape {
                text: Part::Element,
                ..shape("code", "serge-code")
            },
            Kind::Span => Shape {
                text: Part::Element,
                ..shape("span", "serge-span")
            },
            // `tabindex` lets the keyboard scroll what does not fit.
            Kind::CodeBlock => Shape {
                attrs: &[("tabindex", "0")],
                inner: &[Inner {
                    tag: "code",
                    attrs: NONE,
                }],
                text: Part::Inner(0),
                ..shape("pre", "serge-code-block")
            },
            Kind::List => Shape {
                name: Part::Element,
                ..shape("ul", "serge-list")
            },
            Kind::ListItem => Shape {
                name: Part::Element,
                text: Part::Element,
                ..shape("li", "serge-list-item")
            },
            // `loading` first: an image starts to load when it gets `src`.
            Kind::Image => Shape {
                attrs: &[("loading", "lazy"), ("decoding", "async")],
                name: Part::Element,
                ..shape("img", "serge-image")
            },
            Kind::Table => Shape {
                attrs: &[("tabindex", "0")],
                inner: &[Inner {
                    tag: "table",
                    attrs: NONE,
                }],
                content: Part::Inner(0),
                name: Part::Inner(0),
                ..shape("div", "serge-table")
            },
            Kind::TableHead => Shape {
                name: Part::Element,
                ..shape("thead", "serge-table-head")
            },
            Kind::TableBody => Shape {
                name: Part::Element,
                ..shape("tbody", "serge-table-body")
            },
            Kind::TableRow => Shape {
                name: Part::Element,
                ..shape("tr", "serge-table-row")
            },
            Kind::TableCell => Shape {
                name: Part::Element,
                text: Part::Element,
                ..shape("td", "serge-table-cell")
            },
            Kind::Disclosure => Shape {
                inner: &[Inner {
                    tag: "summary",
                    attrs: NONE,
                }],
                name: Part::Element,
                text: Part::Inner(0),
                ..shape("details", "serge-disclosure")
            },
            Kind::SkipLink => Shape {
                name: Part::Element,
                text: Part::Element,
                ..shape("a", "serge-skip-link")
            },
            // Its title is for targets that do not draw it.
            Kind::Prose => shape("div", "serge-prose"),
            Kind::Quote => shape("blockquote", "serge-quote"),
            Kind::Rule => shape("hr", "serge-rule"),
            Kind::Strike => Shape {
                text: Part::Element,
                ..shape("del", "serge-strike")
            },
            Kind::Break => shape("br", "serge-break"),
        }
    }

    /// The problem of a `child` written directly in a widget of this kind,
    /// when HTML does not allow it: the parser that reads a server-rendered
    /// page then moves or splits the elements.
    pub fn misplaced(self, child: Kind) -> Option<String> {
        let belongs = |place: &str| {
            Some(format!(
                "`{child:?}` belongs in {place}, not in `{self:?}`: the browser drops or moves it"
            ))
        };
        match child {
            Kind::TableHead | Kind::TableBody if self != Kind::Table => return belongs("`Table`"),
            Kind::TableRow if !matches!(self, Kind::TableHead | Kind::TableBody) => {
                return belongs("`TableHead` or `TableBody`");
            }
            Kind::TableCell if self != Kind::TableRow => return belongs("`TableRow`"),
            Kind::ListItem if self != Kind::List => return belongs("`List`"),
            _ => {}
        }
        let holds = |what: &str| Some(format!("`{self:?}` holds {what}, not `{child:?}`"));
        match self {
            Kind::Table if !matches!(child, Kind::TableHead | Kind::TableBody) => {
                holds("`TableHead` and `TableBody`")
            }
            Kind::TableHead | Kind::TableBody if child != Kind::TableRow => holds("`TableRow`s"),
            Kind::TableRow if child != Kind::TableCell => holds("`TableCell`s"),
            Kind::List if child != Kind::ListItem => holds("`ListItem`s"),
            Kind::Link if child == Kind::Link => holds("no other link"),
            Kind::Paragraph
            | Kind::Heading
            | Kind::Strong
            | Kind::Em
            | Kind::Code
            | Kind::Span
            | Kind::Strike
                if !child.is_phrasing() =>
            {
                holds("text and inline widgets (`Strong`, `Em`, `Code`, `Span`, `Link`, `Image`)")
            }
            _ => None,
        }
    }

    /// The problem of writing `attr` on a widget of this kind: a name its
    /// element may not have, an image whose size is not known.
    pub fn attribute_problem(self, shape: &Shape, attr: Attr, value: &AttrValue) -> Option<String> {
        match attr {
            Attr::Label if shape.name == Part::None && !value.as_str().is_empty() => Some(format!(
                "the label `{}` of a `{self:?}` is not written: its element has no role to name; add one (`role: Role::Region`)",
                value.as_str()
            )),
            Attr::Source => {
                let asset = value.as_asset().filter(|a| a.size().is_none())?;
                Some(format!(
                    "the size of the image `{}` is not known, so the page moves when it loads: use `web_asset!(\"..\")` or `WebAsset::new(\"{0}\").with_size(width, height)`",
                    asset.url()
                ))
            }
            _ => None,
        }
    }

    /// Whether HTML allows its element in a paragraph.
    const fn is_phrasing(self) -> bool {
        self.is_inline()
            || matches!(
                self,
                Kind::Image
                    | Kind::Button
                    | Kind::Input
                    | Kind::Slider
                    | Kind::Checkbox
                    | Kind::SkipLink
                    | Kind::Break
            )
    }
}

impl Widget {
    /// Its HTML shape ([`Kind::shape_as`]).
    pub fn shape(&self) -> Shape {
        self.kind.shape_as(self.form)
    }
}

/// An HTML attribute and its value; `None` removes it.
pub type HtmlAttribute = (&'static str, Option<String>);

/// The HTML attributes an [`Attr`] that is nothing else in the DOM (no
/// text, no live state) is written to, and the part of `shape` they go on,
/// in the order both renderers write them. Empty for the other attributes.
pub fn html_attributes(shape: &Shape, attr: Attr, value: &AttrValue) -> (Part, Vec<HtmlAttribute>) {
    let filled = |v: &AttrValue| Some(v.as_str().to_owned()).filter(|s| !s.is_empty());
    match attr {
        Attr::Label => (shape.name, vec![("aria-label", filled(value))]),
        Attr::Anchor => (Part::Element, vec![("id", filled(value))]),
        // An empty `alt` says that the image is decoration.
        Attr::Alt => (
            Part::Element,
            vec![("alt", Some(value.as_str().to_owned()))],
        ),
        Attr::Source => {
            let asset = value.as_asset();
            let size = asset.and_then(|a| a.size());
            let url = asset.map(|a| a.url().to_owned()).filter(|u| !u.is_empty());
            (
                Part::Element,
                vec![
                    ("width", size.map(|s| s.0.to_string())),
                    ("height", size.map(|s| s.1.to_string())),
                    ("src", url),
                ],
            )
        }
        Attr::Eager => {
            let loading = if value.as_bool() { "eager" } else { "lazy" };
            (Part::Element, vec![("loading", Some(loading.to_owned()))])
        }
        Attr::Priority if value.as_bool() => (
            Part::Element,
            vec![
                ("loading", Some("eager".to_owned())),
                ("fetchpriority", Some("high".to_owned())),
            ],
        ),
        Attr::Priority => (Part::Element, vec![("fetchpriority", None)]),
        Attr::Language => (
            Part::Inner(0),
            vec![("class", filled(value).map(|l| format!("language-{l}")))],
        ),
        Attr::Open => (
            Part::Element,
            vec![("open", value.as_bool().then(String::new))],
        ),
        _ => (Part::None, Vec::new()),
    }
}

/// Escapes an HTML text node. Quotes are only special in attributes, and a
/// page of code has many.
pub fn escape_text(value: &str, out: &mut String) {
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
}

/// The comments both web renderers put around a reactive region (`if`, a
/// component call): `<!--region-->` … `<!--/region-->`.
pub const REGION_MARKER: &str = "region";
/// Around a keyed list (`for`).
pub const LIST_MARKER: &str = "for";
/// Around each item of a keyed list.
pub const ITEM_MARKER: &str = "item";

/// The `style` of a progress bar's fill at `value` (0.0–1.0, clamped).
pub fn progress_fill_style(value: f32) -> String {
    format!("width: {}%", value.clamp(0.0, 1.0) * 100.0)
}

/// The HTML attribute an [`Attr`](crate::Attr) is written to on the
/// shape's input (`value`, `min`, …), when it has one there.
pub const fn input_attribute(attr: crate::Attr) -> Option<&'static str> {
    use crate::Attr;
    match attr {
        Attr::Value | Attr::InputText => Some("value"),
        Attr::Min => Some("min"),
        Attr::Max => Some("max"),
        Attr::Step => Some("step"),
        Attr::Placeholder => Some("placeholder"),
        Attr::Checked => Some("checked"),
        _ => None,
    }
}

/// The text of a number attribute (`value`, `min`, `max`, `step`): `step`
/// 0 is continuous (`any`).
pub fn number_attribute(attr: crate::Attr, v: f32) -> String {
    if attr == crate::Attr::Step && v <= 0.0 {
        "any".into()
    } else {
        format!("{v}")
    }
}

/// Whether attribute `i` of a widget is in its place's template: a source
/// literal that is not overridden later and lives in HTML (cloned with the
/// node), not in a live property (an input's text, a checkbox's state, a
/// slider's value).
///
/// Both web renderers apply a widget's attributes in one order, the
/// template's first (its style when every style property is a source
/// literal, these attributes, then [`web_in_template`] ones), then the rest
/// in declaration order, so server and browser HTML have the same bytes.
pub fn in_template(
    kind: Kind,
    attrs: &[(crate::Attr, crate::Prop<crate::AttrValue>)],
    i: usize,
) -> bool {
    use crate::Attr;
    let (a, p) = &attrs[i];
    let html = match a {
        Attr::InputText | Attr::Checked => false,
        Attr::Value => kind.shape().fill != Part::None,
        _ => true,
    };
    html && p.is_const() && !attrs[i + 1..].iter().any(|(b, _)| b == a)
}

/// Whether `web::` attribute `i` is in its place's template (see
/// [`in_template`]).
pub fn web_in_template(web: &[(&'static str, crate::Prop<String>)], i: usize) -> bool {
    let (n, p) = &web[i];
    p.is_const() && !web[i + 1..].iter().any(|(m, _)| m == n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_its_own_class_and_consistent_parts() {
        let mut classes: Vec<_> = Kind::ALL.iter().map(|k| k.shape().class).collect();
        classes.sort_unstable();
        classes.dedup();
        assert_eq!(classes.len(), Kind::ALL.len());
        for k in Kind::ALL {
            let s = k.shape();
            for p in [s.text, s.input, s.fill] {
                if let Part::Inner(i) = p {
                    assert!(i < s.inner.len(), "{k:?}");
                }
            }
            if s.is_void() {
                assert!(s.inner.is_empty() && s.text == Part::None, "{k:?}");
            }
            assert!(s.class.starts_with("serge-"));
        }
        assert_eq!(progress_fill_style(0.5), "width: 50%");
        assert_eq!(progress_fill_style(2.0), "width: 100%");
        assert_eq!(number_attribute(crate::Attr::Step, 0.0), "any");
        assert_eq!(number_attribute(crate::Attr::Max, 2.5), "2.5");
    }
}
