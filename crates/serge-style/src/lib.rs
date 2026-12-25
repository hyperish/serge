//! `serge-style` — design tokens and the style IR shared by both targets
//! (`docs/02-architecture.md` §1). Colors in styles are theme roles
//! ([`ThemeColor`]) or fixed colors ([`StyleColor`]). The web target writes
//! the properties a widget sets as CSS ([`props_css`]), the same in every
//! theme; native targets resolve a [`Style`] for the layout solver and the
//! scene collector, so the web bundle never contains a layout solver.
//! Layout is flexbox with wrapping, overflow and positioning; responsive
//! pages come from intrinsic sizing (wrap, basis, min/max, percent), not
//! media queries.

use std::fmt;

mod props;
pub mod scale;
mod theme;

pub use props::{LINE_HEIGHT, Style, StyleProp, props_css};
pub use theme::{
    CONTRAST_PAIRS, ContrastIssue, Palette, StyleColor, Theme, ThemeColor, contrast_ratio,
};

/// An sRGB color with straight alpha.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Color {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Alpha (255 is opaque).
    pub a: u8,
}

impl Color {
    /// Fully transparent.
    pub const TRANSPARENT: Color = Color::rgba(0, 0, 0, 0);
    /// Black.
    pub const BLACK: Color = Color::rgb(0, 0, 0);
    /// White.
    pub const WHITE: Color = Color::rgb(255, 255, 255);

    /// An opaque color.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color { r, g, b, a: 255 }
    }

    /// A color with alpha.
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
        Color { r, g, b, a }
    }

    /// `0xRRGGBB`, opaque.
    pub const fn hex(rgb: u32) -> Color {
        Color::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
    }

    /// The same color with alpha `a` (0.0–1.0).
    pub fn with_alpha(self, a: f32) -> Color {
        Color {
            a: (a.clamp(0.0, 1.0) * 255.0).round() as u8,
            ..self
        }
    }

    /// Linear mix toward `other` by `t` (0.0–1.0).
    pub fn mix(self, other: Color, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Color::rgba(
            m(self.r, other.r),
            m(self.g, other.g),
            m(self.b, other.b),
            m(self.a, other.a),
        )
    }

    /// CSS form: `rgba(r, g, b, a)`.
    pub fn css(self) -> String {
        format!(
            "rgba({}, {}, {}, {})",
            self.r,
            self.g,
            self.b,
            f32::from(self.a) / 255.0
        )
    }
}

/// A length.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Length {
    /// Decided by the layout (content or stretch).
    #[default]
    Auto,
    /// Logical pixels (`16px`).
    Px(f32),
    /// Percent of the parent (`50%`).
    Percent(f32),
    /// Multiples of the root font size, 16 px (`1.5rem`).
    Rem(f32),
}

impl Length {
    /// Logical pixels, resolving `rem` (percent and auto are `None`).
    pub fn px(self) -> Option<f32> {
        match self {
            Length::Px(v) => Some(v),
            Length::Rem(v) => Some(v * ROOT_FONT_SIZE),
            Length::Auto | Length::Percent(_) => None,
        }
    }

    /// CSS form.
    pub fn css(self) -> String {
        match self {
            Length::Auto => "auto".into(),
            Length::Px(v) => format!("{v}px"),
            Length::Percent(v) => format!("{v}%"),
            Length::Rem(v) => format!("{v}rem"),
        }
    }
}

impl From<f32> for Length {
    fn from(v: f32) -> Self {
        Length::Px(v)
    }
}

impl From<i32> for Length {
    fn from(v: i32) -> Self {
        Length::Px(v as f32)
    }
}

/// The root font size in logical pixels.
pub const ROOT_FONT_SIZE: f32 = 16.0;

/// `16px` in `ui!` becomes `px(16.0)`.
pub fn px(v: f32) -> Length {
    Length::Px(v)
}

/// `50%` in `ui!` becomes `pct(50.0)`.
pub fn pct(v: f32) -> Length {
    Length::Percent(v)
}

/// `1.5rem` in `ui!` becomes `rem(1.5)`.
pub fn rem(v: f32) -> Length {
    Length::Rem(v)
}

/// How a container places its children.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Layout {
    /// Top to bottom (`v_stack`).
    #[default]
    Column,
    /// Left to right (`h_stack`).
    Row,
}

/// Cross-axis and main-axis alignment.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Align {
    /// Children take the full cross size (cross axis only).
    #[default]
    Stretch,
    /// At the start.
    Start,
    /// Centered.
    Center,
    /// At the end.
    End,
    /// Space between children (main axis only).
    SpaceBetween,
}

impl Align {
    pub(crate) fn css(self, main: bool) -> &'static str {
        match self {
            Align::Stretch if main => "flex-start",
            Align::Stretch => "stretch",
            Align::Start => "flex-start",
            Align::Center => "center",
            Align::End => "flex-end",
            Align::SpaceBetween if main => "space-between",
            Align::SpaceBetween => "stretch",
        }
    }
}

/// What a box does with content larger than itself. On the web a box that
/// is not `Visible` in one axis clips in both (CSS turns the other axis's
/// `visible` into `auto`); native targets clip the same way.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Overflow {
    /// Content may draw outside the box.
    #[default]
    Visible,
    /// Content outside the box's padding box is clipped.
    Hidden,
    /// Clipped, and scrollable when larger than the box (CSS `auto`: scroll
    /// bars only when needed). Native targets clip; scrolling inside a box
    /// comes with native scroll containers.
    Scroll,
}

impl Overflow {
    pub(crate) fn css(self) -> &'static str {
        match self {
            Overflow::Visible => "visible",
            Overflow::Hidden => "hidden",
            Overflow::Scroll => "auto",
        }
    }
}

/// How an image fills a box of another shape (CSS `object-fit`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Fit {
    /// Stretched to the box.
    #[default]
    Fill,
    /// Scaled to cover the box, keeping its shape; the rest is cut off.
    Cover,
    /// Scaled to fit inside the box, keeping its shape.
    Contain,
}

impl Fit {
    pub(crate) fn css(self) -> &'static str {
        match self {
            Fit::Fill => "fill",
            Fit::Cover => "cover",
            Fit::Contain => "contain",
        }
    }
}

/// Where a box goes. Every serge widget is positioned, so an `Absolute`
/// child is placed against its parent on every target.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Position {
    /// In its parent's flow; the insets (`top`, `left`, ..) move it without
    /// moving its siblings.
    #[default]
    Relative,
    /// Out of the flow: placed by its insets inside its parent's padding
    /// box, over its siblings.
    Absolute,
    /// In the flow; on the web it sticks at its insets while its scroll
    /// container scrolls past it. Native targets, which have no scroll
    /// containers yet, lay it out in the flow without an offset.
    Sticky,
}

impl Position {
    pub(crate) fn css(self) -> &'static str {
        match self {
            Position::Relative => "relative",
            Position::Absolute => "absolute",
            Position::Sticky => "sticky",
        }
    }
}

impl fmt::Display for Length {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.css())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_and_colors() {
        assert_eq!(rem(2.0).px(), Some(32.0));
        assert_eq!(scale::SPACE_4.px(), Some(16.0));
        assert_eq!(Color::hex(0x102030), Color::rgb(16, 32, 48));
    }
}
