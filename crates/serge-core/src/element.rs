//! The view tree `ui!` builds: a description that each target mounts (DOM
//! nodes on the web, a retained node tree on native).

use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use hyve::Scope;
use serge_style::{Style, StyleProp};

use crate::content::Token;
use crate::form::{Form, WebAsset};
use crate::paint::{PaintCtx, Rect};

/// A piece of UI. What `ui!` and `#[component]` functions return.
#[must_use = "an Element does nothing until it is mounted"]
#[derive(Clone)]
pub struct Element(pub Node);

impl Element {
    /// Nothing.
    pub fn empty() -> Element {
        Element(Node::Empty)
    }

    /// Several elements in order.
    pub fn fragment(children: Vec<Element>) -> Element {
        Element(Node::Fragment(children.into_iter().map(|e| e.0).collect()))
    }

    /// `inner`, mounted in a view whose scope is a child of `scope` (a
    /// screen under its feature's scope).
    pub fn scoped(scope: Scope, inner: Element) -> Element {
        Element(Node::Scoped(scope, Box::new(inner.0)))
    }
}

impl fmt::Debug for Element {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A node of the view tree.
#[derive(Clone)]
pub enum Node {
    /// Nothing.
    Empty,
    /// A built-in widget.
    Widget(Box<Widget>),
    /// Text among the widgets of a sentence (`Paragraph { "Run " Code { ..
    /// } }`): on the web a text node with no element of its own. Only inside
    /// widgets that mix the two ([`Kind::is_rich`]).
    Text(Prop<String>),
    /// Children in order.
    Fragment(Vec<Node>),
    /// A reactive region (`if`, a component whose properties read signals):
    /// rebuilt, in a fresh view, when what the closure read changes.
    Region(Rc<dyn Fn() -> Element>),
    /// A keyed list (`for`): items are kept, moved or dropped by key.
    Keyed(Rc<Keyed>),
    /// A subtree mounted in a view under the given scope.
    Scoped(Scope, Box<Node>),
}

impl fmt::Debug for Node {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Node::Empty => f.write_str("Empty"),
            Node::Widget(w) => f
                .debug_struct("Widget")
                .field("kind", &w.kind)
                .field("children", &w.children)
                .finish_non_exhaustive(),
            Node::Text(p) => match p {
                Prop::Static(t) | Prop::Const(t) => f.debug_tuple("Text").field(t).finish(),
                Prop::Dynamic(_) => f.write_str("Text(..)"),
            },
            Node::Fragment(c) => f.debug_tuple("Fragment").field(c).finish(),
            Node::Region(_) => f.write_str("Region(..)"),
            Node::Keyed(_) => f.write_str("Keyed(..)"),
            Node::Scoped(_, n) => f.debug_tuple("Scoped").field(n).finish(),
        }
    }
}

/// One item of a keyed list.
pub struct KeyedItem {
    /// Identity: items with the same key are kept (and moved) across updates.
    pub key: u64,
    /// The item's value, to notice when it changed under the same key.
    pub value: Rc<dyn std::any::Any>,
    /// Whether two values (of this item's type) are equal.
    pub same: fn(&dyn std::any::Any, &dyn std::any::Any) -> bool,
    /// Builds the item's view (new keys and changed values).
    pub build: Box<dyn FnOnce() -> Element>,
}

/// A keyed list: `items` is evaluated reactively.
pub struct Keyed {
    /// The current items in order.
    pub items: Box<dyn Fn() -> Vec<KeyedItem>>,
}

/// The built-in widgets.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    /// A plain container.
    View,
    /// A container with spacing between children.
    Stack,
    /// A surface with padding, border and rounded corners.
    Card,
    /// Text.
    Text,
    /// A push button.
    Button,
    /// A horizontal slider over a range.
    Slider,
    /// A single-line text field.
    Input,
    /// A checkbox with a label.
    Checkbox,
    /// A custom-drawn area (`paint(bounds, ctx)`).
    Canvas,
    /// A horizontal bar showing 0.0–1.0.
    ProgressBar,
    /// Text that navigates to a route when activated.
    Link,
    /// A title of one of six levels.
    Heading,
    /// A paragraph: text with inline widgets in it.
    Paragraph,
    /// Important words of a sentence.
    Strong,
    /// Stressed words of a sentence.
    Em,
    /// Code in a sentence.
    Code,
    /// A piece of a sentence with no meaning of its own.
    Span,
    /// Lines of code.
    CodeBlock,
    /// A bulleted or numbered list.
    List,
    /// An item of a list.
    ListItem,
    /// An image.
    Image,
    /// A table.
    Table,
    /// A table's header rows.
    TableHead,
    /// A table's rows.
    TableBody,
    /// A row of cells.
    TableRow,
    /// A cell.
    TableCell,
    /// A title that shows and hides what is under it.
    Disclosure,
    /// A link past the navigation, seen only while it has the keyboard
    /// focus. Native windows leave it out.
    SkipLink,
    /// A document compiled from Markdown. Native windows draw a box with its
    /// title.
    Prose,
    /// A quotation in a document.
    Quote,
    /// A line between two parts of a document.
    Rule,
    /// Words of a document that no longer hold.
    Strike,
    /// A line break in a document's paragraph.
    Break,
}

impl Kind {
    /// The properties a widget of this kind starts from, over
    /// [`Style::default`]: the same in every theme (colors are roles). The
    /// web writes them as the kind's class rule in `serge.css`; native
    /// targets resolve them with the widget's own.
    pub const fn base_props(self) -> &'static [StyleProp] {
        use StyleProp as P;
        use serge_style::{Align, Layout, Length::Px, Length::Rem, StyleColor, ThemeColor::*};
        // Constructors only, so each slice is promoted to a static.
        use StyleColor::Theme as T;
        match self {
            Kind::View | Kind::Text => &[],
            Kind::Stack => &[P::Gap(Rem(0.5))],
            Kind::Card => &[
                P::Padding(Rem(1.0)),
                P::Gap(Rem(0.5)),
                P::Background(T(Surface, 100)),
                P::Radius(Rem(0.75)),
                P::BorderWidth(Px(1.0)),
                P::BorderColor(T(Border, 100)),
            ],
            Kind::Button => &[
                P::PaddingX(Rem(0.875)),
                P::PaddingY(Rem(0.5)),
                P::Radius(Rem(0.5)),
                P::Background(T(Primary, 100)),
                P::Color(T(OnPrimary, 100)),
                P::FontWeight(600),
                P::Align(Align::Center),
                P::Justify(Align::Center),
            ],
            Kind::Slider => &[P::Height(Rem(1.5)), P::MinWidth(Rem(7.5))],
            Kind::Input => &[
                P::PaddingX(Rem(0.625)),
                P::PaddingY(Rem(0.375)),
                P::Radius(Rem(0.375)),
                P::BorderWidth(Px(1.0)),
                P::BorderColor(T(Border, 100)),
                P::Background(T(Surface, 100)),
                P::MinWidth(Rem(10.0)),
            ],
            Kind::Checkbox => &[
                P::Layout(Layout::Row),
                P::Gap(Rem(0.5)),
                P::Align(Align::Center),
            ],
            Kind::Canvas => &[P::Height(Rem(7.5))],
            Kind::ProgressBar => &[
                P::Height(Rem(0.5)),
                P::Radius(Rem(0.25)),
                P::Background(T(Border, 100)),
            ],
            Kind::Link => &[P::Color(T(Primary, 100))],
            Kind::Heading
            | Kind::Em
            | Kind::Span
            | Kind::Table
            | Kind::TableHead
            | Kind::TableBody
            | Kind::Strike
            | Kind::Rule
            | Kind::Break => &[],
            Kind::Prose => &[P::Gap(Rem(1.0))],
            Kind::Quote => &[P::PaddingX(Rem(1.0)), P::Gap(Rem(0.75))],
            Kind::Paragraph | Kind::ListItem => &[P::LineHeight(1.6)],
            Kind::Strong => &[P::FontWeight(700)],
            Kind::Code => &[
                P::Background(T(CodeBackground, 100)),
                P::Radius(Rem(0.25)),
                P::PaddingX(Rem(0.25)),
            ],
            Kind::CodeBlock => &[
                P::PaddingX(Rem(1.0)),
                P::PaddingY(Rem(0.75)),
                P::Radius(Rem(0.5)),
                P::Background(T(CodeBackground, 100)),
                P::FontSize(Rem(0.875)),
                P::LineHeight(1.6),
                P::OverflowX(serge_style::Overflow::Scroll),
            ],
            Kind::List => &[P::Gap(Rem(0.25))],
            Kind::Image => &[P::MaxWidth(serge_style::Length::Percent(100.0))],
            Kind::TableRow => &[P::Layout(Layout::Row)],
            Kind::TableCell => &[
                P::PaddingX(Rem(0.75)),
                P::PaddingY(Rem(0.5)),
                P::LineHeight(1.5),
                P::Grow(1.0),
                P::Basis(Px(0.0)),
                P::MinWidth(Px(0.0)),
            ],
            Kind::Disclosure => &[P::Gap(Rem(0.5))],
            Kind::SkipLink => &[
                P::PaddingX(Rem(1.0)),
                P::PaddingY(Rem(0.5)),
                P::Radius(Rem(0.5)),
                P::Background(T(Primary, 100)),
                P::Color(T(OnPrimary, 100)),
                P::FontWeight(600),
            ],
        }
    }

    /// Whether it is part of a sentence: allowed inside a paragraph.
    pub const fn is_inline(self) -> bool {
        matches!(
            self,
            Kind::Strong | Kind::Em | Kind::Code | Kind::Span | Kind::Link | Kind::Strike
        )
    }

    /// Whether it takes text and widgets in any order.
    pub const fn is_rich(self) -> bool {
        self.is_inline()
            || matches!(
                self,
                Kind::Heading | Kind::Paragraph | Kind::ListItem | Kind::TableCell
            )
    }

    /// The resolved style a widget of this kind starts from.
    pub fn base_style(self) -> Style {
        let mut s = Style::default();
        for p in self.base_props() {
            s.apply(p);
        }
        s
    }
}

/// A property value: fixed, or recomputed (and re-applied) when the signals
/// it reads change.
pub enum Prop<T> {
    /// Fixed for this widget (evaluated once; may differ between widgets
    /// built at the same place, like `padding: gap`).
    Static(T),
    /// A literal in the source (`padding: 16px`, `"Save"`): the same for
    /// every widget built at the same place, so the web target bakes it
    /// into that place's template.
    Const(T),
    /// Recomputed reactively.
    Dynamic(Rc<dyn Fn() -> T>),
}

impl<T: Clone + 'static> Prop<T> {
    /// The current value (tracked when called inside an effect).
    pub fn get(&self) -> T {
        match self {
            Prop::Static(v) | Prop::Const(v) => v.clone(),
            Prop::Dynamic(f) => f(),
        }
    }

    /// Transforms the value.
    pub fn map<U: 'static>(self, f: impl Fn(T) -> U + 'static) -> Prop<U> {
        match self {
            Prop::Static(v) => Prop::Static(f(v)),
            Prop::Const(v) => Prop::Const(f(v)),
            Prop::Dynamic(g) => Prop::Dynamic(Rc::new(move || f(g()))),
        }
    }

    /// Whether the value can change.
    pub fn is_dynamic(&self) -> bool {
        matches!(self, Prop::Dynamic(_))
    }

    /// Whether the value is a source literal ([`Prop::Const`]).
    pub fn is_const(&self) -> bool {
        matches!(self, Prop::Const(_))
    }
}

impl<T: Clone> Clone for Prop<T> {
    fn clone(&self) -> Self {
        match self {
            Prop::Static(v) => Prop::Static(v.clone()),
            Prop::Const(v) => Prop::Const(v.clone()),
            Prop::Dynamic(f) => Prop::Dynamic(f.clone()),
        }
    }
}

/// The place in the source a `ui!` widget was written (one `static` per
/// widget node). Widgets built at the same place have the same shape and
/// the same [`Prop::Const`] values; `parent` is the enclosing widget's place
/// when this one is its direct child in the same `ui!`.
#[derive(Debug)]
pub struct Site {
    /// The enclosing widget's place.
    pub parent: Option<&'static Site>,
}

impl Site {
    /// A place under `parent`.
    pub const fn new(parent: Option<&'static Site>) -> Site {
        Site { parent }
    }

    /// Whether `self` is a direct child written inside `parent`.
    pub fn is_child_of(&self, parent: &Site) -> bool {
        self.parent.is_some_and(|p| std::ptr::eq(p, parent))
    }
}

/// A widget attribute other than style.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Attr {
    /// Button, checkbox and text label; link text.
    Text,
    /// Slider value, progress value.
    Value,
    /// Slider minimum.
    Min,
    /// Slider maximum.
    Max,
    /// Slider step (0 for continuous).
    Step,
    /// Checkbox state.
    Checked,
    /// Input text.
    InputText,
    /// Input placeholder.
    Placeholder,
    /// Link target.
    Href,
    /// Disabled state.
    Disabled,
    /// The accessible name.
    Label,
    /// A heading's anchor (`#install`).
    Anchor,
    /// An image's file.
    Source,
    /// What an image shows, in words.
    Alt,
    /// Whether an image loads with the page ([`AttrValue::Bool`]) rather
    /// than when it comes near.
    Eager,
    /// Whether an image is the first to load.
    Priority,
    /// Whether a disclosure is open.
    Open,
    /// A code block's language.
    Language,
    /// A code block's highlighted code, in place of its text.
    Tokens,
}

/// An attribute value.
#[derive(Clone, PartialEq, Debug)]
pub enum AttrValue {
    /// Text.
    Str(String),
    /// A number.
    Num(f32),
    /// A flag.
    Bool(bool),
    /// A file the web build serves.
    Asset(WebAsset),
    /// Highlighted code.
    Tokens(&'static [(Token, &'static str)]),
}

impl AttrValue {
    /// The text, or `""`.
    pub fn as_str(&self) -> &str {
        match self {
            AttrValue::Str(s) => s,
            _ => "",
        }
    }

    /// The number, or 0.
    pub fn as_num(&self) -> f32 {
        match self {
            AttrValue::Num(n) => *n,
            _ => 0.0,
        }
    }

    /// The flag, or false.
    pub fn as_bool(&self) -> bool {
        matches!(self, AttrValue::Bool(true))
    }

    /// The file, if it is one.
    pub fn as_asset(&self) -> Option<&WebAsset> {
        match self {
            AttrValue::Asset(a) => Some(a),
            _ => None,
        }
    }
}

/// A paint callback.
pub type PaintFn = Rc<dyn Fn(Rect, &mut PaintCtx)>;

/// An event handler of a built-in widget.
#[derive(Clone)]
pub enum Handler {
    /// `clicked` (buttons, links).
    Clicked(Rc<dyn Fn()>),
    /// `changed(v)` of a slider.
    ChangedNum(Rc<dyn Fn(f32)>),
    /// `changed(text)` of an input.
    ChangedText(Rc<dyn Fn(String)>),
    /// `changed(checked)` of a checkbox.
    ChangedBool(Rc<dyn Fn(bool)>),
    /// `submitted` of an input (Enter).
    Submitted(Rc<dyn Fn()>),
    /// `paint(bounds, ctx)` of a canvas.
    Paint(PaintFn),
    /// An external producer mounted inside a canvas region.
    Viewport(crate::viewport::Viewport),
}

/// The mouse cursor over a widget on native targets (`native::cursor`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Cursor {
    /// The platform default.
    #[default]
    Default,
    /// A pointing hand.
    Pointer,
    /// A text beam.
    Text,
}

/// A built-in widget with its properties.
#[derive(Clone)]
pub struct Widget {
    /// What it is.
    pub kind: Kind,
    /// The properties fixed when it is built (`role`, a heading's `level`).
    pub form: Form,
    /// Style properties in order (later ones win).
    pub style: Vec<Prop<StyleProp>>,
    /// Other attributes.
    pub attrs: Vec<(Attr, Prop<AttrValue>)>,
    /// Event handlers.
    pub handlers: Vec<Handler>,
    /// `web::*` attributes (HTML attribute name, value); ignored on native.
    pub web: Vec<(&'static str, Prop<String>)>,
    /// `native::cursor`; ignored on the web.
    pub cursor: Option<Cursor>,
    /// Children.
    pub children: Vec<Node>,
    /// Where it was written in a `ui!` (none when built in code).
    pub site: Option<&'static Site>,
}

impl Widget {
    /// An empty widget of `kind`.
    pub fn new(kind: Kind) -> Widget {
        Widget {
            kind,
            form: Form::default(),
            style: Vec::new(),
            attrs: Vec::new(),
            handlers: Vec::new(),
            web: Vec::new(),
            cursor: None,
            children: Vec::new(),
            site: None,
        }
    }

    /// The attribute's property, if set (the last one wins).
    pub fn attr(&self, a: Attr) -> Option<&Prop<AttrValue>> {
        self.attrs
            .iter()
            .rev()
            .find(|(k, _)| *k == a)
            .map(|(_, v)| v)
    }

    /// The resolved style now (tracked inside an effect), for native
    /// targets: colors stay theme roles until the scene is collected.
    pub fn resolve_style(kind: Kind, form: Form, props: &[Prop<StyleProp>]) -> Style {
        let mut s = kind.base_style();
        for p in form.props(kind) {
            s.apply(p);
        }
        for p in props {
            s.apply(&p.get());
        }
        s
    }

    /// The CSS of the style properties set on this widget now, the same in
    /// every theme (tracked inside an effect): its inline `style` on the
    /// web. The kind's defaults are its class rule.
    pub fn style_css(props: &[Prop<StyleProp>]) -> String {
        let values: Vec<StyleProp> = props.iter().map(Prop::get).collect();
        serge_style::props_css(&values)
    }
}

/// A callback a component takes as an event (`Callback<Args>` argument; the
/// parent writes `name(args) => { .. }`).
pub struct Callback<A = ()>(Rc<dyn Fn(A)>);

impl<A> Callback<A> {
    /// A callback running `f`.
    pub fn new(f: impl Fn(A) + 'static) -> Self {
        Callback(Rc::new(f))
    }

    /// Calls it.
    pub fn call(&self, args: A) {
        (self.0)(args)
    }
}

impl<A> Clone for Callback<A> {
    fn clone(&self) -> Self {
        Callback(self.0.clone())
    }
}

impl<A> fmt::Debug for Callback<A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Callback(..)")
    }
}

/// What can stand where an element is expected (`{expr}` in `ui!`).
pub trait IntoElement {
    /// The element.
    fn into_element(self) -> Element;
}

impl IntoElement for Element {
    fn into_element(self) -> Element {
        self
    }
}

impl IntoElement for () {
    fn into_element(self) -> Element {
        Element::empty()
    }
}

impl<E: IntoElement> IntoElement for Option<E> {
    fn into_element(self) -> Element {
        self.map_or_else(Element::empty, IntoElement::into_element)
    }
}

impl<E: IntoElement> IntoElement for Vec<E> {
    fn into_element(self) -> Element {
        Element::fragment(self.into_iter().map(IntoElement::into_element).collect())
    }
}

/// Hashes a `for` key.
pub fn key_hash<K: Hash>(key: &K) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut h);
    h.finish()
}
