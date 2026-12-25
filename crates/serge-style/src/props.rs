//! Style properties, the resolved style native targets lay out and draw,
//! and the CSS both web renderers write: a widget's declarations are only
//! the properties its `ui!` set ([`props_css`]); its kind's defaults are a
//! class rule in `serge.css`.

use crate::{
    Align, Fit, Layout, Length, Overflow, Position, ROOT_FONT_SIZE, StyleColor, ThemeColor,
};

/// The line height widgets start from, in multiples of the font size.
pub const LINE_HEIGHT: f32 = 1.25;

/// One style property and its value.
#[derive(Clone, PartialEq, Debug)]
pub enum StyleProp {
    /// Width.
    Width(Length),
    /// Height.
    Height(Length),
    /// Minimum width.
    MinWidth(Length),
    /// Maximum width.
    MaxWidth(Length),
    /// Padding on all sides.
    Padding(Length),
    /// Horizontal padding.
    PaddingX(Length),
    /// Vertical padding.
    PaddingY(Length),
    /// Space between children.
    Gap(Length),
    /// Child placement.
    Layout(Layout),
    /// Cross-axis alignment of children.
    Align(Align),
    /// Main-axis alignment of children.
    Justify(Align),
    /// Background color.
    Background(StyleColor),
    /// Text color.
    Color(StyleColor),
    /// Corner radius.
    Radius(Length),
    /// Border width.
    BorderWidth(Length),
    /// Border color.
    BorderColor(StyleColor),
    /// Font size.
    FontSize(Length),
    /// Font weight (100–900).
    FontWeight(u16),
    /// Line height, in multiples of the font size.
    LineHeight(f32),
    /// How an image fills its box.
    Fit(Fit),
    /// Share of free main-axis space.
    Grow(f32),
    /// Minimum height.
    MinHeight(Length),
    /// Maximum height.
    MaxHeight(Length),
    /// Whether children wrap onto new lines when they do not fit.
    Wrap(bool),
    /// Main-axis size before growing and shrinking (`flex-basis`).
    Basis(Length),
    /// Overflow in both axes.
    Overflow(Overflow),
    /// Horizontal overflow.
    OverflowX(Overflow),
    /// Vertical overflow.
    OverflowY(Overflow),
    /// Positioning.
    Position(Position),
    /// All four insets.
    Inset(Length),
    /// Top inset.
    Top(Length),
    /// Right inset.
    Right(Length),
    /// Bottom inset.
    Bottom(Length),
    /// Left inset.
    Left(Length),
}

/// A resolved style: every property has a value (the defaults, then the
/// widget kind's, then the `ui!` properties in order). Colors stay theme
/// roles until a native renderer resolves them against its theme.
#[derive(Clone, PartialEq, Debug)]
pub struct Style {
    /// Width.
    pub width: Length,
    /// Height.
    pub height: Length,
    /// Minimum width.
    pub min_width: Length,
    /// Maximum width.
    pub max_width: Length,
    /// Padding (left/right).
    pub padding_x: Length,
    /// Padding (top/bottom).
    pub padding_y: Length,
    /// Space between children.
    pub gap: Length,
    /// Child placement.
    pub layout: Layout,
    /// Cross-axis alignment.
    pub align: Align,
    /// Main-axis alignment.
    pub justify: Align,
    /// Background.
    pub background: StyleColor,
    /// Text color.
    pub color: StyleColor,
    /// Corner radius.
    pub radius: Length,
    /// Border width.
    pub border_width: Length,
    /// Border color.
    pub border_color: StyleColor,
    /// Font size.
    pub font_size: Length,
    /// Font weight.
    pub font_weight: u16,
    /// Line height, in multiples of the font size.
    pub line_height: f32,
    /// How an image fills its box.
    pub fit: Fit,
    /// Flex grow.
    pub grow: f32,
    /// Minimum height.
    pub min_height: Length,
    /// Maximum height.
    pub max_height: Length,
    /// Children wrap.
    pub wrap: bool,
    /// Flex basis.
    pub basis: Length,
    /// Horizontal overflow.
    pub overflow_x: Overflow,
    /// Vertical overflow.
    pub overflow_y: Overflow,
    /// Positioning.
    pub position: Position,
    /// Top inset.
    pub top: Length,
    /// Right inset.
    pub right: Length,
    /// Bottom inset.
    pub bottom: Length,
    /// Left inset.
    pub left: Length,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            width: Length::Auto,
            height: Length::Auto,
            min_width: Length::Auto,
            max_width: Length::Auto,
            padding_x: Length::Px(0.0),
            padding_y: Length::Px(0.0),
            gap: Length::Px(0.0),
            layout: Layout::Column,
            align: Align::Stretch,
            justify: Align::Start,
            background: StyleColor::TRANSPARENT,
            color: StyleColor::theme(ThemeColor::Text),
            radius: Length::Px(0.0),
            border_width: Length::Px(0.0),
            border_color: StyleColor::TRANSPARENT,
            font_size: Length::Rem(1.0),
            font_weight: 400,
            line_height: LINE_HEIGHT,
            fit: Fit::Fill,
            grow: 0.0,
            min_height: Length::Auto,
            max_height: Length::Auto,
            wrap: false,
            basis: Length::Auto,
            overflow_x: Overflow::Visible,
            overflow_y: Overflow::Visible,
            position: Position::Relative,
            top: Length::Auto,
            right: Length::Auto,
            bottom: Length::Auto,
            left: Length::Auto,
        }
    }
}

impl Style {
    /// Applies one property.
    pub fn apply(&mut self, prop: &StyleProp) {
        match *prop {
            StyleProp::Width(v) => self.width = v,
            StyleProp::Height(v) => self.height = v,
            StyleProp::MinWidth(v) => self.min_width = v,
            StyleProp::MaxWidth(v) => self.max_width = v,
            StyleProp::Padding(v) => {
                self.padding_x = v;
                self.padding_y = v;
            }
            StyleProp::PaddingX(v) => self.padding_x = v,
            StyleProp::PaddingY(v) => self.padding_y = v,
            StyleProp::Gap(v) => self.gap = v,
            StyleProp::Layout(v) => self.layout = v,
            StyleProp::Align(v) => self.align = v,
            StyleProp::Justify(v) => self.justify = v,
            StyleProp::Background(v) => self.background = v,
            StyleProp::Color(v) => self.color = v,
            StyleProp::Radius(v) => self.radius = v,
            StyleProp::BorderWidth(v) => self.border_width = v,
            StyleProp::BorderColor(v) => self.border_color = v,
            StyleProp::FontSize(v) => self.font_size = v,
            StyleProp::FontWeight(v) => self.font_weight = v,
            StyleProp::LineHeight(v) => self.line_height = v,
            StyleProp::Fit(v) => self.fit = v,
            StyleProp::Grow(v) => self.grow = v,
            StyleProp::MinHeight(v) => self.min_height = v,
            StyleProp::MaxHeight(v) => self.max_height = v,
            StyleProp::Wrap(v) => self.wrap = v,
            StyleProp::Basis(v) => self.basis = v,
            StyleProp::Overflow(v) => {
                self.overflow_x = v;
                self.overflow_y = v;
            }
            StyleProp::OverflowX(v) => self.overflow_x = v,
            StyleProp::OverflowY(v) => self.overflow_y = v,
            StyleProp::Position(v) => self.position = v,
            StyleProp::Inset(v) => {
                self.top = v;
                self.right = v;
                self.bottom = v;
                self.left = v;
            }
            StyleProp::Top(v) => self.top = v,
            StyleProp::Right(v) => self.right = v,
            StyleProp::Bottom(v) => self.bottom = v,
            StyleProp::Left(v) => self.left = v,
        }
    }

    /// Whether the box clips its children: either axis is not
    /// [`Overflow::Visible`], as on the web.
    pub fn clips(&self) -> bool {
        self.overflow_x != Overflow::Visible || self.overflow_y != Overflow::Visible
    }

    /// Font size in logical pixels.
    pub fn font_px(&self) -> f32 {
        self.font_size.px().unwrap_or(ROOT_FONT_SIZE)
    }

    /// The rule all widget classes start from in `serge.css`, the same in
    /// every theme. The properties whose CSS initial value is serge's
    /// default (min/max height, wrap, basis, overflow, insets) are left out,
    /// so form controls keep the browser's own overflow.
    pub fn to_css(&self) -> String {
        let props = [
            StyleProp::Layout(self.layout),
            StyleProp::Align(self.align),
            StyleProp::Justify(self.justify),
            StyleProp::Width(self.width),
            StyleProp::Height(self.height),
            StyleProp::MinWidth(self.min_width),
            StyleProp::MaxWidth(self.max_width),
            StyleProp::PaddingY(self.padding_y),
            StyleProp::PaddingX(self.padding_x),
            StyleProp::Gap(self.gap),
            StyleProp::Background(self.background),
            StyleProp::Color(self.color),
            StyleProp::Radius(self.radius),
            StyleProp::BorderWidth(self.border_width),
            StyleProp::BorderColor(self.border_color),
            StyleProp::FontSize(self.font_size),
            StyleProp::FontWeight(self.font_weight),
            StyleProp::LineHeight(self.line_height),
            StyleProp::Grow(self.grow),
            StyleProp::Position(self.position),
        ];
        let mut out = Declarations::default();
        out.push("display", "flex".into());
        out.push("box-sizing", "border-box".into());
        out.push("border-style", "solid".into());
        for p in &props {
            out.add(p);
        }
        out.css()
    }
}

/// The CSS declarations of `props` in order, the same in every theme
/// (`padding: 2px; color: var(--serge-muted);`): what a widget's inline
/// `style` holds. A later property replaces the declarations of an earlier
/// one it covers.
pub fn props_css<'a>(props: impl IntoIterator<Item = &'a StyleProp>) -> String {
    let mut out = Declarations::default();
    for p in props {
        out.add(p);
    }
    out.css()
}

/// Declarations in order, one per CSS property.
#[derive(Default)]
struct Declarations(Vec<(&'static str, String)>);

impl Declarations {
    fn push(&mut self, name: &'static str, value: String) {
        self.0.retain(|(n, _)| *n != name);
        self.0.push((name, value));
    }

    /// A shorthand (`padding`, `overflow`, `inset`) covers the longhands set
    /// before it.
    fn shorthand(&mut self, name: &'static str, value: String, longhands: &[&str]) {
        self.0.retain(|(n, _)| !longhands.contains(n));
        self.push(name, value);
    }

    fn add(&mut self, prop: &StyleProp) {
        const SIDES: [&str; 4] = [
            "padding-top",
            "padding-right",
            "padding-bottom",
            "padding-left",
        ];
        match *prop {
            StyleProp::Width(v) => self.push("width", v.css()),
            StyleProp::Height(v) => self.push("height", v.css()),
            StyleProp::MinWidth(v) => self.push("min-width", min_css(v)),
            StyleProp::MaxWidth(v) => self.push("max-width", max_css(v)),
            StyleProp::Padding(v) => self.shorthand("padding", v.css(), &SIDES),
            StyleProp::PaddingX(v) => {
                self.push("padding-left", v.css());
                self.push("padding-right", v.css());
            }
            StyleProp::PaddingY(v) => {
                self.push("padding-top", v.css());
                self.push("padding-bottom", v.css());
            }
            StyleProp::Gap(v) => self.push("gap", v.css()),
            StyleProp::Layout(v) => self.push(
                "flex-direction",
                match v {
                    Layout::Column => "column",
                    Layout::Row => "row",
                }
                .into(),
            ),
            StyleProp::Align(v) => self.push("align-items", v.css(false).into()),
            StyleProp::Justify(v) => self.push("justify-content", v.css(true).into()),
            StyleProp::Background(v) => self.push("background", v.css()),
            StyleProp::Color(v) => self.push("color", v.css()),
            StyleProp::Radius(v) => self.push("border-radius", v.css()),
            StyleProp::BorderWidth(v) => self.push("border-width", v.css()),
            StyleProp::BorderColor(v) => self.push("border-color", v.css()),
            StyleProp::FontSize(v) => self.push("font-size", v.css()),
            StyleProp::FontWeight(v) => self.push("font-weight", v.to_string()),
            StyleProp::LineHeight(v) => self.push("line-height", v.to_string()),
            StyleProp::Fit(v) => self.push("object-fit", v.css().into()),
            StyleProp::Grow(v) => self.push("flex-grow", v.to_string()),
            StyleProp::MinHeight(v) => self.push("min-height", v.css()),
            StyleProp::MaxHeight(v) => self.push("max-height", max_css(v)),
            StyleProp::Wrap(v) => self.push("flex-wrap", if v { "wrap" } else { "nowrap" }.into()),
            StyleProp::Basis(v) => self.push("flex-basis", v.css()),
            StyleProp::Overflow(v) => {
                self.shorthand("overflow", v.css().into(), &["overflow-x", "overflow-y"])
            }
            StyleProp::OverflowX(v) => self.push("overflow-x", v.css().into()),
            StyleProp::OverflowY(v) => self.push("overflow-y", v.css().into()),
            StyleProp::Position(v) => self.push("position", v.css().into()),
            StyleProp::Inset(v) => {
                self.shorthand("inset", v.css(), &["top", "right", "bottom", "left"])
            }
            StyleProp::Top(v) => self.push("top", v.css()),
            StyleProp::Right(v) => self.push("right", v.css()),
            StyleProp::Bottom(v) => self.push("bottom", v.css()),
            StyleProp::Left(v) => self.push("left", v.css()),
        }
    }

    fn css(&self) -> String {
        let mut out = String::new();
        for (name, value) in &self.0 {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(name);
            out.push_str(": ");
            out.push_str(value);
            out.push(';');
        }
        out
    }
}

/// `min-width: auto` lets a flex item grow past its container to fit its
/// content; serge's default is `0`, so long text wraps instead (the web
/// writes it in the class rule; native layout keeps its own minimum).
fn min_css(v: Length) -> String {
    match v {
        Length::Auto => "0".into(),
        v => v.css(),
    }
}

fn max_css(v: Length) -> String {
    match v {
        Length::Auto => "none".into(),
        v => v.css(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Color, pct, px, rem};

    #[test]
    fn styles_apply_in_order() {
        let mut s = Style::default();
        s.apply(&StyleProp::Padding(px(16.0)));
        s.apply(&StyleProp::PaddingX(px(4.0)));
        s.apply(&StyleProp::Layout(Layout::Row));
        assert_eq!((s.padding_x, s.padding_y), (px(4.0), px(16.0)));
        assert_eq!(s.color, StyleColor::theme(ThemeColor::Text));
        assert_eq!(s.font_px(), 16.0);
        let css = s.to_css();
        assert!(
            css.starts_with("display: flex; box-sizing: border-box;"),
            "{css}"
        );
        assert!(
            css.contains("padding-top: 16px; padding-bottom: 16px; padding-left: 4px;"),
            "{css}"
        );
        assert!(css.contains("flex-direction: row;"), "{css}");
        assert!(css.contains("color: var(--serge-text);"), "{css}");
        assert!(css.contains("min-width: 0; max-width: none;"), "{css}");
    }

    #[test]
    fn inline_css_holds_only_the_properties_set() {
        assert_eq!(props_css(&[]), "");
        let props = [
            StyleProp::PaddingX(px(4.0)),
            StyleProp::Color(ThemeColor::Muted.into()),
            StyleProp::Padding(rem(1.5)),
            StyleProp::Background(ThemeColor::Primary.with_alpha(0.1)),
            StyleProp::Color(Color::hex(0x102030).into()),
        ];
        assert_eq!(
            props_css(&props),
            "padding: 1.5rem; background: color-mix(in srgb, var(--serge-primary) 10%, transparent); color: rgba(16, 32, 48, 1);"
        );
        assert_eq!(
            props_css(&[StyleProp::Padding(px(2.0)), StyleProp::PaddingY(px(8.0))]),
            "padding: 2px; padding-top: 8px; padding-bottom: 8px;"
        );
    }

    #[test]
    fn layout_properties_write_their_css() {
        let props = [
            StyleProp::Wrap(true),
            StyleProp::Basis(rem(15.0)),
            StyleProp::OverflowX(Overflow::Scroll),
            StyleProp::Overflow(Overflow::Hidden),
            StyleProp::Position(Position::Absolute),
            StyleProp::Top(px(2.0)),
            StyleProp::Inset(px(0.0)),
            StyleProp::Right(pct(10.0)),
            StyleProp::MaxHeight(Length::Auto),
            StyleProp::MinHeight(px(40.0)),
        ];
        assert_eq!(
            props_css(&props),
            "flex-wrap: wrap; flex-basis: 15rem; overflow: hidden; position: absolute; inset: 0px; right: 10%; max-height: none; min-height: 40px;"
        );
        let mut s = Style::default();
        for p in &props {
            s.apply(p);
        }
        assert!(s.clips());
        assert_eq!((s.top, s.right, s.left), (px(0.0), pct(10.0), px(0.0)));
        assert_eq!(s.position, Position::Absolute);
        assert!(!Style::default().clips());
        let base = Style::default().to_css();
        assert!(base.ends_with("position: relative;"), "{base}");
        assert!(!base.contains("overflow"), "{base}");
    }
}
