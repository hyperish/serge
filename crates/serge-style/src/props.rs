//! Style properties, the resolved style native targets lay out and draw,
//! and the CSS both web renderers write: a widget's declarations are only
//! the properties its `ui!` set ([`props_css`]); its kind's defaults are a
//! class rule in `serge.css`.

use crate::{Align, Layout, Length, ROOT_FONT_SIZE, StyleColor, ThemeColor};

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
    /// Share of free main-axis space.
    Grow(f32),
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
    /// Flex grow.
    pub grow: f32,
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
            grow: 0.0,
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
            StyleProp::Grow(v) => self.grow = v,
        }
    }

    /// Font size in logical pixels.
    pub fn font_px(&self) -> f32 {
        self.font_size.px().unwrap_or(ROOT_FONT_SIZE)
    }

    /// Every property as CSS declarations, the same in every theme: the
    /// rule all widget classes start from in `serge.css`.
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
            StyleProp::Grow(self.grow),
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

    /// `padding` covers the four sides set before it.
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
            StyleProp::Grow(v) => self.push("flex-grow", v.to_string()),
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
    use crate::{Color, px, rem};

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
}
