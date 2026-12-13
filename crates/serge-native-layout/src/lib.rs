//! `serge-native-layout` — flexbox layout of serge's style IR on `taffy`
//! (pinned, `docs/02-architecture.md` §3). Taffy reads child indices directly
//! from the scene. Per-pass style, measurement and layout data use dense arrays.
mod compact;
#[cfg(test)]
mod reference;

use serge_style::{Align, Layout, Length, Overflow, Position, Style};
use taffy::prelude::{Dimension, FlexDirection, LengthPercentage, LengthPercentageAuto, Size};

/// A node to lay out: its style, whether its content is measured, and its
/// children (indices into the same slice).
#[derive(Debug, Clone)]
pub struct LayoutNode {
    /// The style.
    pub style: Style,
    /// Whether [`compute`] asks the measure function for its content size.
    pub measured: bool,
    /// Children in order.
    pub children: Vec<usize>,
}

/// A node's box relative to its parent's top-left corner.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LayoutBox {
    /// Left.
    pub x: f32,
    /// Top.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

fn dim(l: Length) -> Dimension {
    match l {
        Length::Auto => Dimension::auto(),
        Length::Percent(p) => Dimension::percent(p / 100.0),
        other => Dimension::length(other.px().unwrap_or(0.0)),
    }
}

fn lpa(l: Length) -> LengthPercentageAuto {
    match l {
        Length::Auto => LengthPercentageAuto::auto(),
        Length::Percent(p) => LengthPercentageAuto::percent(p / 100.0),
        other => LengthPercentageAuto::length(other.px().unwrap_or(0.0)),
    }
}

fn lp(l: Length) -> LengthPercentage {
    match l {
        Length::Percent(p) => LengthPercentage::percent(p / 100.0),
        other => LengthPercentage::length(other.px().unwrap_or(0.0)),
    }
}

/// One axis's overflow. As in CSS, `Visible` next to a clipping axis
/// becomes `auto` (here `Scroll`).
fn overflow(o: Overflow, clips: bool) -> taffy::Overflow {
    match o {
        Overflow::Visible if clips => taffy::Overflow::Scroll,
        Overflow::Visible => taffy::Overflow::Visible,
        Overflow::Hidden => taffy::Overflow::Hidden,
        // No scroll bar width is reserved, as with overlay scroll bars.
        Overflow::Scroll => taffy::Overflow::Scroll,
    }
}

fn to_taffy(s: &Style) -> taffy::Style {
    let pad_x = lp(s.padding_x);
    let pad_y = lp(s.padding_y);
    let border = lp(s.border_width);
    taffy::Style {
        display: taffy::Display::Flex,
        flex_direction: match s.layout {
            Layout::Column => FlexDirection::Column,
            Layout::Row => FlexDirection::Row,
        },
        size: Size {
            width: dim(s.width),
            height: dim(s.height),
        },
        min_size: Size {
            width: lpa(s.min_width),
            height: lpa(s.min_height),
        },
        max_size: Size {
            width: lpa(s.max_width),
            height: lpa(s.max_height),
        },
        flex_wrap: if s.wrap {
            taffy::FlexWrap::Wrap
        } else {
            taffy::FlexWrap::NoWrap
        },
        flex_basis: dim(s.basis),
        overflow: taffy::Point {
            x: overflow(s.overflow_x, s.clips()),
            y: overflow(s.overflow_y, s.clips()),
        },
        // Every widget is positioned, as on the web, so an absolute child is
        // placed against its parent.
        position: match s.position {
            Position::Relative => taffy::Position::Relative,
            Position::Absolute => taffy::Position::Absolute,
            Position::Sticky => taffy::Position::Sticky,
        },
        inset: taffy::Rect {
            left: lpa(s.left),
            right: lpa(s.right),
            top: lpa(s.top),
            bottom: lpa(s.bottom),
        },
        padding: taffy::Rect {
            left: pad_x,
            right: pad_x,
            top: pad_y,
            bottom: pad_y,
        },
        border: taffy::Rect {
            left: border,
            right: border,
            top: border,
            bottom: border,
        },
        gap: Size {
            width: lp(s.gap),
            height: lp(s.gap),
        },
        align_items: (match s.align {
            Align::Stretch | Align::SpaceBetween => taffy::AlignItems::STRETCH,
            Align::Start => taffy::AlignItems::FLEX_START,
            Align::Center => taffy::AlignItems::CENTER,
            Align::End => taffy::AlignItems::FLEX_END,
        }),
        justify_content: (match s.justify {
            Align::Stretch | Align::Start => taffy::JustifyContent::FLEX_START,
            Align::Center => taffy::JustifyContent::CENTER,
            Align::End => taffy::JustifyContent::FLEX_END,
            Align::SpaceBetween => taffy::JustifyContent::SPACE_BETWEEN,
        }),
        flex_grow: s.grow,
        flex_shrink: if s.layout == Layout::Row { 1.0 } else { 0.0 },
        margin: taffy::Rect {
            left: LengthPercentageAuto::length(0.0),
            right: LengthPercentageAuto::length(0.0),
            top: LengthPercentageAuto::length(0.0),
            bottom: LengthPercentageAuto::length(0.0),
        },
        ..Default::default()
    }
}

/// What a measure function is given: a width the content must fit (when
/// known), for wrapping text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WidthHint {
    /// The content must be exactly this wide.
    Exact(f32),
    /// The content may wrap at this width.
    AtMost(f32),
    /// As narrow as it can get.
    Min,
    /// No wrapping.
    Max,
}

/// Lays out `nodes` from `root` in `width` × `height` (height `None`: as
/// tall as the content) and returns each node's box relative to its parent.
/// `measure(index, hint)` gives the content size of measured nodes.
pub fn compute(
    nodes: &[LayoutNode],
    root: usize,
    width: f32,
    height: Option<f32>,
    mut measure: impl FnMut(usize, WidthHint) -> (f32, f32),
) -> Vec<LayoutBox> {
    compact::compute(nodes, root, width, height, &mut measure)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serge_style::{Overflow, Position, StyleProp, pct, px};

    #[test]
    fn columns_with_padding_and_gap() {
        let mut card = Style::default();
        card.apply(&StyleProp::Padding(px(12.0)));
        card.apply(&StyleProp::Gap(px(8.0)));
        let leaf = Style::default();
        let nodes = vec![
            LayoutNode {
                style: card,
                measured: false,
                children: vec![1, 2],
            },
            LayoutNode {
                style: leaf.clone(),
                measured: true,
                children: vec![],
            },
            LayoutNode {
                style: leaf,
                measured: true,
                children: vec![],
            },
        ];
        let boxes = compute(&nodes, 0, 200.0, None, |_, _| (50.0, 20.0));
        assert_eq!(
            boxes[1],
            LayoutBox {
                x: 12.0,
                y: 12.0,
                width: 176.0,
                height: 20.0
            }
        );
        assert_eq!(boxes[2].y, 40.0);
        assert_eq!(boxes[0].height, 72.0);
    }

    #[test]
    fn rows_wrap_and_absolute_children_sit_at_their_insets() {
        let mut row = Style::default();
        for p in [
            StyleProp::Layout(Layout::Row),
            StyleProp::Wrap(true),
            StyleProp::Gap(px(10.0)),
            StyleProp::Padding(px(5.0)),
        ] {
            row.apply(&p);
        }
        let mut card = Style::default();
        card.apply(&StyleProp::Basis(px(160.0)));
        card.apply(&StyleProp::Grow(1.0));
        card.apply(&StyleProp::Height(px(40.0)));
        let mut badge = Style::default();
        for p in [
            StyleProp::Position(Position::Absolute),
            StyleProp::Top(px(4.0)),
            StyleProp::Right(px(6.0)),
            StyleProp::Width(px(12.0)),
            StyleProp::Height(pct(50.0)),
        ] {
            badge.apply(&p);
        }
        let mut clip = card.clone();
        clip.apply(&StyleProp::Overflow(Overflow::Hidden));
        let node = |style: &Style, children: Vec<usize>| LayoutNode {
            style: style.clone(),
            measured: false,
            children,
        };
        let nodes = vec![
            node(&row, vec![1, 2, 3]),
            node(&card, vec![4]),
            node(&card, vec![]),
            node(&clip, vec![]),
            node(&badge, vec![]),
        ];
        // 375 - 2 * 5 padding = 365: two 160px cards and a gap fit, the
        // third wraps and grows to the full line.
        let boxes = compute(&nodes, 0, 375.0, None, |_, _| (0.0, 0.0));
        assert_eq!((boxes[1].x, boxes[1].y, boxes[1].width), (5.0, 5.0, 178.0));
        assert_eq!((boxes[2].x, boxes[2].y), (193.0, 5.0));
        assert_eq!((boxes[3].x, boxes[3].y, boxes[3].width), (5.0, 55.0, 365.0));
        assert_eq!(boxes[0].height, 100.0);
        // The badge is out of the flow, at its insets inside its card.
        assert_eq!(
            boxes[4],
            LayoutBox {
                x: 178.0 - 6.0 - 12.0,
                y: 4.0,
                width: 12.0,
                height: 20.0
            }
        );
    }
}
