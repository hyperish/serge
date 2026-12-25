//! The widgets of a page of text: titles, paragraphs, lists, code, images,
//! tables and disclosures (`docs/01-dx-and-dsl.md` §1 "콘텐츠 위젯과 head").
//! Complete on the web; native targets draw them simply and name their
//! roles.

use std::marker::PhantomData;

use serge_style::{Fit, StyleProp};

use super::{Link, Styled, attr};
use crate::builder::{Build, Children, FixedValue, IntoProp, Set, Sited, Unset};
use crate::element::{Attr, AttrValue, Element, Kind, Node, Site, Widget};
use crate::form::{CellHeader, Loading, TextVariant, WebAsset};

widgets! {
    /// A paragraph, with inline widgets among its text: `Paragraph { "Run "
    /// Code { "hyve dev" } "." }`.
    Paragraph => Paragraph,
    /// Important words: `Strong { "not" }`.
    Strong => Strong,
    /// Stressed words: `Em { "before" }`.
    Em => Em,
    /// Code in a sentence: `Code { "hyve dev" }`.
    Code => Code,
    /// A piece of a sentence with its own style or behind an `if`: `Span {
    /// color: ThemeColor::Muted, "optional" }`.
    Span => Span,
    /// Lines of code, scrolled sideways: `CodeBlock { lang: "sh", "cargo
    /// install hyve" }`. In text `{{` and `}}` are braces; `code:
    /// include_str!("app.rs")` needs no escapes.
    CodeBlock => CodeBlock,
    /// A bulleted list, or a numbered one: `List { ordered: true, ListItem
    /// { .. } }`.
    List => List,
    /// An item of a `List`: text, inline widgets, or a list inside it.
    ListItem => ListItem,
    /// A table, scrolled sideways when it does not fit: `Table { label:
    /// "Flags", TableHead { .. } TableBody { .. } }`.
    Table => Table,
    /// A table's header rows.
    TableHead => TableHead,
    /// A table's rows.
    TableBody => TableBody,
    /// A row of `TableCell`s.
    TableRow => TableRow,
    /// A cell: `TableCell { "4 KB" }`, or `TableCell { header: true, "Size" }`.
    TableCell => TableCell,
    /// A link past the navigation, seen only while it has the keyboard
    /// focus: `SkipLink { to: "#content", "Skip to content" }`. The first
    /// thing in a page. Native windows leave it out.
    SkipLink => SkipLink,
}

containers!(List, Table, TableHead, TableBody, TableRow);

/// Adds a positional text: the widget's one text, or, once it has other
/// content, a piece among it.
fn add_text(w: &mut Widget, v: impl IntoProp<String>) {
    if w.children.is_empty() && w.attr(Attr::Text).is_none() {
        attr(w, Attr::Text, v, AttrValue::Str);
    } else {
        mix(w);
        w.children.push(Node::Text(v.into_prop()));
    }
}

fn add_child(w: &mut Widget, child: Element) {
    mix(w);
    w.children.push(child.0);
}

/// Turns the widget's one text into the first of its children.
fn mix(w: &mut Widget) {
    w.form.mixed = true;
    if let Some(i) = w.attrs.iter().position(|(a, _)| *a == Attr::Text) {
        let (_, text) = w.attrs.remove(i);
        let text = text.map(|v| match v {
            AttrValue::Str(s) => s,
            _ => String::new(),
        });
        w.children.insert(0, Node::Text(text));
    }
}

macro_rules! rich {
    ($($name:ident $(<$p:ident>)?),* $(,)?) => {$(
        impl $(<$p>)? $name $(<$p>)? {
            #[doc(hidden)]
            pub fn __text(mut self, v: impl IntoProp<String>) -> Self {
                add_text(&mut self.0, v);
                self
            }
        }

        impl $(<$p>)? Children for $name $(<$p>)? {
            fn __child(mut self, child: Element) -> Self {
                add_child(&mut self.0, child);
                self
            }
        }
    )*};
}

rich!(
    Paragraph,
    Strong,
    Em,
    Code,
    Span,
    Link,
    ListItem,
    TableCell,
    Heading<L>,
);

impl Paragraph {
    /// The part it plays: `variant: TextVariant::Lead`. Fixed when it is
    /// built.
    pub fn variant(mut self, v: impl FixedValue<TextVariant>) -> Self {
        self.0.form.variant = v.fixed_value();
        self
    }
}

impl CodeBlock {
    #[doc(hidden)]
    pub fn __text(self, v: impl IntoProp<String>) -> Self {
        self.code(v)
    }

    /// The code: `code: include_str!("../examples/app.rs")`.
    pub fn code(mut self, v: impl IntoProp<String>) -> Self {
        attr(&mut self.0, Attr::Text, v, AttrValue::Str);
        self
    }

    /// Its language, for a highlighter (`lang: "rust"`): the class
    /// `language-rust` on the web.
    pub fn lang(mut self, v: impl IntoProp<String>) -> Self {
        attr(&mut self.0, Attr::Language, v, AttrValue::Str);
        self
    }
}

impl List {
    /// Whether the items are numbered. Fixed when it is built.
    pub fn ordered(mut self, v: impl FixedValue<bool>) -> Self {
        self.0.form.ordered = v.fixed_value();
        self
    }
}

impl TableCell {
    /// Whether it is a header: `header: true` heads its column, `header:
    /// CellHeader::Row` its row. Fixed when it is built.
    pub fn header(mut self, v: impl FixedValue<Option<CellHeader>>) -> Self {
        self.0.form.header = v.fixed_value();
        self
    }
}

impl SkipLink {
    #[doc(hidden)]
    pub fn __text(mut self, v: impl IntoProp<String>) -> Self {
        attr(&mut self.0, Attr::Text, v, AttrValue::Str);
        self
    }

    /// Where the content starts: the `web::id` of the page's `Role::Main`,
    /// after a `#`.
    pub fn to(mut self, v: impl IntoProp<String>) -> Self {
        attr(&mut self.0, Attr::Href, v, AttrValue::Str);
        self
    }
}

/// A builder that is finished once its required properties are set: each
/// missing one is a compile error that names it.
macro_rules! required {
    ($(#[$doc:meta])* $name:ident => $kind:ident,
     $($p:ident: $needs:ident($message:literal, $label:literal)),+) => {
        $(#[$doc])*
        pub struct $name<$($p = Unset),+>(Widget, PhantomData<($($p,)+)>);

        impl $name {
            #[doc(hidden)]
            pub fn __new() -> Self {
                $name(Widget::new(Kind::$kind), PhantomData)
            }
        }

        impl<$($p),+> Styled for $name<$($p),+> {
            fn widget(&mut self) -> &mut Widget {
                &mut self.0
            }
        }

        impl<$($p),+> Sited for $name<$($p),+> {
            fn __site(mut self, site: &'static Site) -> Self {
                self.0.site = Some(site);
                self
            }
        }

        $(
            #[diagnostic::on_unimplemented(message = $message, label = $label)]
            #[doc(hidden)]
            pub trait $needs {}
            impl $needs for Set {}
        )+

        impl<$($p: $needs),+> Build for $name<$($p),+> {
            const REGION: bool = false;
            fn build(self) -> Element {
                Element(Node::Widget(Box::new(self.0)))
            }
        }
    };
}

required! {
    /// A title: `Heading { level: 2, anchor: "install", "Install" }`.
    Heading => Heading,
    L: HeadingNeedsLevel(
        "`Heading` needs the property `level`",
        "add `level` (1 to 6) to this `Heading {{ .. }}`"
    )
}

impl<L> Heading<L> {
    /// Its level, 1 for the page's title to 6. Fixed when it is built.
    pub fn level(mut self, v: impl FixedValue<u8>) -> Heading<Set> {
        let level = v.fixed_value();
        self.0.form.level = level.clamp(1, 6);
        if level != self.0.form.level {
            crate::warn_once(|| format!("a heading's level is 1 to 6, not {level}"));
        }
        Heading(self.0, PhantomData)
    }

    /// A name links can point at: `anchor: "install"` for `#install`.
    pub fn anchor(mut self, v: impl IntoProp<String>) -> Self {
        attr(&mut self.0, Attr::Anchor, v, AttrValue::Str);
        self
    }
}

required! {
    /// An image: `Image { src: web_asset!("img/hero.png"), alt: "The first
    /// screen" }`. As large as the file unless `width` or `height` says
    /// otherwise, and never wider than its parent.
    Image => Image,
    S: ImageNeedsSource(
        "`Image` needs the property `src`",
        "add `src: web_asset!(\"..\")` to this `Image {{ .. }}`"
    ),
    A: ImageNeedsAlt(
        "`Image` needs the property `alt`",
        "add `alt`: what the image shows, or `alt: \"\"` when it is decoration"
    )
}

impl<S, A> Image<S, A> {
    /// The file: `web_asset!("img/hero.png")`, or a URL.
    pub fn src(mut self, v: impl IntoProp<WebAsset>) -> Image<Set, A> {
        attr(&mut self.0, Attr::Source, v, AttrValue::Asset);
        Image(self.0, PhantomData)
    }

    /// What it shows, in words; `""` for decoration.
    pub fn alt(mut self, v: impl IntoProp<String>) -> Image<S, Set> {
        attr(&mut self.0, Attr::Alt, v, AttrValue::Str);
        Image(self.0, PhantomData)
    }

    /// How it fills a box of another shape: `Fit::Cover`, `Fit::Contain`.
    pub fn fit(self, v: impl IntoProp<Fit>) -> Self {
        self.__style(v, StyleProp::Fit)
    }

    /// When it loads: near the visible part of the page
    /// (`Loading::Lazy`, the default) or with the page (`Loading::Eager`).
    pub fn loading(mut self, v: impl IntoProp<Loading>) -> Self {
        let eager = |l| AttrValue::Bool(l == Loading::Eager);
        attr(&mut self.0, Attr::Eager, v, eager);
        self
    }

    /// Whether it is the large image a reader sees first: it loads before
    /// the others.
    pub fn priority(mut self, v: impl IntoProp<bool>) -> Self {
        attr(&mut self.0, Attr::Priority, v, AttrValue::Bool);
        self
    }
}

required! {
    /// A title that shows and hides what is under it: `Disclosure {
    /// summary: "Other platforms", Paragraph { .. } }`.
    Disclosure => Disclosure,
    S: DisclosureNeedsSummary(
        "`Disclosure` needs the property `summary`",
        "add `summary`, the title that is always shown, to this `Disclosure {{ .. }}`"
    )
}

impl<S> Disclosure<S> {
    /// The title, always shown.
    pub fn summary(mut self, v: impl IntoProp<String>) -> Disclosure<Set> {
        attr(&mut self.0, Attr::Text, v, AttrValue::Str);
        Disclosure(self.0, PhantomData)
    }

    /// Whether it starts open. An expression that reads signals sets it
    /// again when they change.
    pub fn open(mut self, v: impl IntoProp<bool>) -> Self {
        attr(&mut self.0, Attr::Open, v, AttrValue::Bool);
        self
    }
}

impl<S> Children for Disclosure<S> {
    fn __child(mut self, child: Element) -> Self {
        self.0.children.push(child.0);
        self
    }
}
