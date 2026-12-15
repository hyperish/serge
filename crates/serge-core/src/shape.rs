//! The HTML shape of each built-in widget, read by both web renderers: the
//! browser (`serge-web-dom`) and the server (`serge-web-ssr`). A widget is
//! one element with a class, fixed attributes and fixed inner elements;
//! its attributes go to the parts the shape names (`docs/02-architecture.md`
//! §2 "스타일 출력의 자리").

use crate::element::Kind;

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
    /// Elements inside it before its children (a checkbox's input and
    /// label, a progress bar's fill).
    pub inner: &'static [Inner],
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
        matches!(self.tag.as_bytes(), b"input")
    }
}

const NONE: &[(&str, &str)] = &[];

const fn shape(tag: &'static str, class: &'static str) -> Shape {
    Shape {
        tag,
        class,
        attrs: NONE,
        inner: &[],
        text: Part::None,
        input: Part::None,
        fill: Part::None,
    }
}

impl Kind {
    /// Every built-in widget kind.
    pub const ALL: [Kind; 11] = [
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
    ];

    /// The widget's HTML shape, the one table both web renderers read.
    pub const fn shape(self) -> Shape {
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
                text: Part::Element,
                ..shape("button", "serge-button")
            },
            Kind::Slider => Shape {
                attrs: &[("type", "range"), ("step", "any")],
                input: Part::Element,
                ..shape("input", "serge-slider")
            },
            Kind::Input => Shape {
                attrs: &[("type", "text")],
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
                text: Part::Element,
                ..shape("a", "serge-link")
            },
        }
    }

    /// The DOM element and class ([`Kind::shape`]'s `tag` and `class`).
    pub const fn html(self) -> (&'static str, &'static str) {
        let s = self.shape();
        (s.tag, s.class)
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
        Attr::Text | Attr::Href | Attr::Disabled => None,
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
