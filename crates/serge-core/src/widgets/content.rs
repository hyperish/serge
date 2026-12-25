//! The widgets of a page of text: titles, paragraphs, lists, code, images,
//! tables and disclosures (`docs/01-dx-and-dsl.md` §1 "콘텐츠 위젯과 head").
//! Complete on the web; native targets draw them simply and name their
//! roles.

use std::marker::PhantomData;

use serge_style::{Fit, StyleProp};

use super::{Link, Styled, attr};
use crate::builder::{Build, Children, FixedValue, IntoProp, Lit, Set, Sited, Unset};
use crate::content::{Block, ColumnAlign, Document, Inline};
use crate::element::{Attr, AttrValue, Element, Kind, Node, Prop, Site, Widget};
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
                // A document's children are data: a template of its place
                // would fit only the first document drawn there.
                if self.0.kind != Kind::Prose {
                    self.0.site = Some(site);
                }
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

required! {
    /// A document compiled from Markdown: `Prose { doc: page.body }`. The
    /// web draws it with the widgets of a page of text; a native window
    /// draws a box with its title, for now.
    Prose => Prose,
    D: ProseNeedsDocument(
        "`Prose` needs the property `doc`",
        "add `doc: page.body` to this `Prose {{ .. }}`"
    )
}

impl<D> Prose<D> {
    /// The document. Fixed when it is built.
    pub fn doc(mut self, v: impl FixedValue<Document>) -> Prose<Set> {
        let doc = v.fixed_value();
        attr(&mut self.0, Attr::Text, Lit(doc.title), AttrValue::Str);
        self.0.children = blocks(doc.blocks);
        Prose(self.0, PhantomData)
    }
}

fn node(w: Widget) -> Node {
    Node::Widget(Box::new(w))
}

fn blocks(list: &'static [Block]) -> Vec<Node> {
    let mut out = Vec::with_capacity(list.len());
    for b in list {
        // Loose words in a container: a list item's are its own.
        if let Block::Plain(content) = b {
            let mut span = Widget::new(Kind::Span);
            words(&mut span, content);
            out.push(node(span));
        } else {
            out.push(node(block(b)));
        }
    }
    out
}

fn block(b: &'static Block) -> Widget {
    match b {
        Block::Heading { level, id, content } => {
            let mut w = Widget::new(Kind::Heading);
            w.form.level = *level;
            attr(&mut w, Attr::Anchor, Lit(*id), AttrValue::Str);
            words(&mut w, content);
            w
        }
        Block::Paragraph(content) | Block::Plain(content) => {
            let mut w = Widget::new(Kind::Paragraph);
            words(&mut w, content);
            w
        }
        Block::List { start, items } => {
            let mut w = Widget::new(Kind::List);
            w.form.ordered = start.is_some();
            if let Some(n) = start.filter(|n| *n != 1) {
                w.web.push(("start", Prop::Static(n.to_string())));
            }
            w.children = items.iter().map(|i| node(item(i))).collect();
            w
        }
        Block::Code { lang, tokens } => {
            let mut w = Widget::new(Kind::CodeBlock);
            if !lang.is_empty() {
                attr(&mut w, Attr::Language, Lit(*lang), AttrValue::Str);
            }
            w.attrs
                .push((Attr::Tokens, Prop::Static(AttrValue::Tokens(tokens))));
            w
        }
        Block::Table { align, head, rows } => {
            let mut table = Widget::new(Kind::Table);
            let mut top = Widget::new(Kind::TableHead);
            top.children = vec![row(head, align, Some(CellHeader::Column))];
            let mut body = Widget::new(Kind::TableBody);
            body.children = rows.iter().map(|r| row(r, align, None)).collect();
            table.children = vec![node(top), node(body)];
            table
        }
        Block::Quote(inside) => {
            let mut w = Widget::new(Kind::Quote);
            w.children = blocks(inside);
            w
        }
        Block::Rule => Widget::new(Kind::Rule),
    }
}

fn item(content: &'static [Block]) -> Widget {
    let mut w = Widget::new(Kind::ListItem);
    for b in content {
        match b {
            Block::Plain(content) => words(&mut w, content),
            b => add_child(&mut w, Element(node(block(b)))),
        }
    }
    w
}

fn row(
    cells: &'static [&'static [Inline]],
    align: &[ColumnAlign],
    header: Option<CellHeader>,
) -> Node {
    let mut row = Widget::new(Kind::TableRow);
    for (i, cell) in cells.iter().enumerate() {
        let mut w = Widget::new(Kind::TableCell);
        w.form.header = header;
        words(&mut w, cell);
        let class = match align.get(i) {
            Some(ColumnAlign::Center) => "serge-center",
            Some(ColumnAlign::End) => "serge-end",
            Some(ColumnAlign::Start) | None => "",
        };
        if !class.is_empty() {
            w.web.push(("class", Prop::Static(class.into())));
        }
        row.children.push(node(w));
    }
    node(row)
}

/// Adds a sentence to a widget that takes text and inline widgets.
fn words(w: &mut Widget, content: &'static [Inline]) {
    for i in content {
        let (kind, inside) = match i {
            Inline::Text(text) => {
                add_text(w, Lit(*text));
                continue;
            }
            Inline::Code(text) => {
                let mut code = Widget::new(Kind::Code);
                add_text(&mut code, Lit(*text));
                add_child(w, Element(node(code)));
                continue;
            }
            Inline::Break => {
                add_child(w, Element(node(Widget::new(Kind::Break))));
                continue;
            }
            Inline::Image {
                src,
                size,
                alt,
                title,
            } => {
                let mut image = Widget::new(Kind::Image);
                let file = WebAsset::__file(src, *size);
                attr(&mut image, Attr::Source, Lit(file), AttrValue::Asset);
                attr(&mut image, Attr::Alt, Lit(*alt), AttrValue::Str);
                tooltip(&mut image, title);
                add_child(w, Element(node(image)));
                continue;
            }
            Inline::Strong(inside) => (Kind::Strong, inside),
            Inline::Em(inside) => (Kind::Em, inside),
            Inline::Strike(inside) => (Kind::Strike, inside),
            Inline::Link {
                href,
                title,
                content,
            } => {
                let mut link = Widget::new(Kind::Link);
                attr(&mut link, Attr::Href, Lit(*href), AttrValue::Str);
                tooltip(&mut link, title);
                words(&mut link, content);
                add_child(w, Element(node(link)));
                continue;
            }
        };
        let mut inline = Widget::new(kind);
        words(&mut inline, inside);
        add_child(w, Element(node(inline)));
    }
}

fn tooltip(w: &mut Widget, title: &str) {
    if !title.is_empty() {
        w.web.push(("title", Prop::Static(title.into())));
    }
}
